//! Self-contained native PDF export backed by an embedded Typst compiler.

pub mod ast_to_typst;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::FontStore;
use typst_pdf::PdfOptions;
use uuid::Uuid;

use crate::document_model::{KaghazDocument, extract_kaghaz_media_id};
use crate::docx_writer::relationships::MediaResolver;
use crate::error::AppError;

use ast_to_typst::{TypstRenderBundle, serialize_document_to_typst};

/// Process-wide Typst standard library and cross-platform font store.
///
/// Scanning system font descriptors once and loading faces lazily via `FontStore`
/// keeps repeated PDF exports fast while ensuring Persian (`Vazirmatn`,
/// `Noto Sans Arabic`, `Tahoma`, etc.) and embedded fallback fonts are available.
struct TypstShared {
    library: LazyHash<Library>,
    fonts: FontStore,
}

static TYPST_SHARED: LazyLock<TypstShared> = LazyLock::new(|| {
    let mut fonts = FontStore::new();
    fonts.extend(typst_kit::fonts::system());
    fonts.extend(typst_kit::fonts::embedded());

    TypstShared {
        library: LazyHash::new(<Library as LibraryExt>::default()),
        fonts,
    }
});

/// In-memory `typst::World` serving the generated Typst markup and virtual `/media/*` assets.
struct KaghazTypstWorld {
    main_id: FileId,
    main_source: Source,
    virtual_files: HashMap<String, Bytes>,
}

impl KaghazTypstWorld {
    fn from_bundle(
        bundle: TypstRenderBundle,
        resolver: Option<&MediaResolver<'_>>,
    ) -> Result<Self, AppError> {
        let main_vpath = VirtualPath::new("main.typ").map_err(|err| {
            AppError::internal_with_details("Failed to construct virtual Typst main path", format!("{err:?}"))
        })?;
        let main_id = RootedPath::new(VirtualRoot::Project, main_vpath).intern();
        let main_source = Source::new(main_id, bundle.markup);

        let mut virtual_files = HashMap::with_capacity(bundle.media_refs.len());
        for media_ref in bundle.media_refs {
            let raw_bytes = resolve_media_bytes(&media_ref.source_uri, resolver)?;
            virtual_files.insert(media_ref.virtual_path, Bytes::new(raw_bytes));
        }

        Ok(Self {
            main_id,
            main_source,
            virtual_files,
        })
    }
}

impl World for KaghazTypstWorld {
    fn library(&self) -> &LazyHash<Library> {
        &TYPST_SHARED.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        TYPST_SHARED.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main_id
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main_id {
            Ok(self.main_source.clone())
        } else {
            Err(FileError::NotFound(PathBuf::from(id.vpath().get_with_slash())))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main_id {
            Ok(Bytes::from_string(self.main_source.text().to_owned()))
        } else {
            let vpath = id.vpath().get_with_slash();
            self.virtual_files
                .get(vpath)
                .cloned()
                .ok_or_else(|| FileError::NotFound(PathBuf::from(vpath)))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        TYPST_SHARED.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_secs() as i64;
        let offset_secs = offset.map(|d| d.seconds().round() as i64).unwrap_or(0);
        let adjusted_secs = now_secs.saturating_add(offset_secs);
        let days = adjusted_secs.div_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        Datetime::from_ymd(year, month, day)
    }
}

/// Converts a Unix day count (since 1970-01-01) into `(year, month, day)` in the proleptic Gregorian calendar.
fn civil_from_days(days_since_epoch: i64) -> (i32, u8, u8) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m as u8, d as u8)
}

fn resolve_media_bytes(
    source_uri: &str,
    resolver: Option<&MediaResolver<'_>>,
) -> Result<Vec<u8>, AppError> {
    if let Some(media_id) = extract_kaghaz_media_id(source_uri) {
        let lookup = resolver.ok_or_else(|| {
            AppError::validation_with_details(
                "Cannot resolve kaghaz-media:// URI without an active SessionState media store",
                format!("Unresolved media_id '{media_id}'"),
            )
        })?;
        let (_mime, bytes) = lookup(media_id).ok_or_else(|| {
            AppError::validation_with_details(
                "Referenced kaghaz-media:// image was not found in SessionState media store",
                format!("Missing media_id '{media_id}'"),
            )
        })?;
        return Ok(bytes);
    }

    let rest = source_uri.strip_prefix("data:").ok_or_else(|| {
        AppError::validation("ImageInline dataUri must start with 'data:' or 'kaghaz-media://'")
    })?;
    let (_meta, payload) = rest.split_once(";base64,").ok_or_else(|| {
        AppError::validation("ImageInline dataUri must contain ';base64,'")
    })?;

    let cleaned: String = payload.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    BASE64_STANDARD.decode(cleaned.as_bytes()).map_err(|err| {
        AppError::validation_with_details(
            "Invalid base64 image payload in ImageInline",
            err.to_string(),
        )
    })
}

fn format_diagnostics(diags: &[SourceDiagnostic]) -> String {
    diags
        .iter()
        .map(|d| {
            if d.hints.is_empty() {
                d.message.to_string()
            } else {
                let hints: Vec<String> = d.hints.iter().map(|h| h.v.to_string()).collect();
                format!("{} (hint: {})", d.message, hints.join("; "))
            }
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Validates and compiles a `KaghazDocument` into PDF bytes in memory via embedded Typst.
pub fn compile_document_to_pdf_bytes(
    doc: &KaghazDocument,
    resolver: Option<&MediaResolver<'_>>,
) -> Result<Vec<u8>, AppError> {
    let bundle = serialize_document_to_typst(doc)?;
    let world = KaghazTypstWorld::from_bundle(bundle, resolver)?;

    let warned = typst::compile(&world);
    let paged_doc = warned.output.map_err(|errs| {
        AppError::internal_with_details("Typst PDF compilation failed", format_diagnostics(&errs))
    })?;

    typst_pdf::pdf(&paged_doc, &PdfOptions::default()).map_err(|errs| {
        AppError::internal_with_details("Typst PDF rendering failed", format_diagnostics(&errs))
    })
}

/// Ensures the target path ends with `.pdf` (preserving existing `.pdf` case-insensitively).
pub fn ensure_pdf_extension(mut path: PathBuf) -> PathBuf {
    let has_pdf = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
    if !has_pdf {
        path.set_extension("pdf");
    }
    path
}

/// Compiles `doc` to PDF and atomically writes it to `output_path` (with `.pdf` extension).
pub fn export_document_to_pdf_path(
    doc: &KaghazDocument,
    output_path: &Path,
    resolver: Option<&MediaResolver<'_>>,
) -> Result<PathBuf, AppError> {
    let final_path = ensure_pdf_extension(output_path.to_path_buf());
    let pdf_bytes = compile_document_to_pdf_bytes(doc, resolver)?;
    write_pdf_bytes_atomically(&pdf_bytes, &final_path)?;
    Ok(final_path)
}

fn write_pdf_bytes_atomically(bytes: &[u8], target_path: &Path) -> Result<(), AppError> {
    let parent = target_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    if !parent.exists() {
        fs::create_dir_all(parent).map_err(|err| {
            AppError::io_with_details(
                format!("Failed to create target directory '{}'", parent.display()),
                err.to_string(),
            )
        })?;
    }

    let tmp_path: PathBuf = parent.join(format!(".kaghaz-tmp-{}.pdf", Uuid::new_v4()));

    let write_res: Result<(), AppError> = (|| {
        let mut file = File::create(&tmp_path).map_err(|err| {
            AppError::io_with_details(
                format!("Failed to create temporary PDF file '{}'", tmp_path.display()),
                err.to_string(),
            )
        })?;
        file.write_all(bytes).map_err(|err| {
            AppError::io_with_details("Failed writing temporary PDF payload", err.to_string())
        })?;
        file.sync_all().map_err(|err| {
            AppError::io_with_details("Failed syncing temporary PDF file", err.to_string())
        })?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::io_with_details(
            format!("Failed to write PDF '{}'", target_path.display()),
            err.to_string(),
        ));
    }

    Ok(())
}

