//! Atomic ZIP `.docx` package assembly and disk persistence.

use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::document_model::{KaghazDocument, validate_document};
use crate::error::AppError;

use super::content_types::build_content_types_xml;
use super::document_xml::build_document_xml;
use super::header_footer_xml::HeaderFooterRegistry;
use super::metadata_xml::{build_app_props_xml, build_core_props_xml};
use super::numbering_xml::{NumberingRegistry, build_numbering_xml};
use super::relationships::{
    HyperlinkRegistry, MediaRegistry, MediaResolver, build_document_rels_xml, build_root_rels_xml,
};
use super::styles_xml::build_styles_xml;

/// Validates and serializes a `KaghazDocument` into an in-memory `.docx` ZIP archive.
pub fn assemble_docx_bytes(doc: &KaghazDocument) -> Result<Vec<u8>, AppError> {
    assemble_docx_bytes_with_resolver(doc, None)
}

/// Validates and serializes a `KaghazDocument` resolving any `kaghaz-media://` URIs via `resolver`.
pub fn assemble_docx_bytes_with_resolver(
    doc: &KaghazDocument,
    resolver: Option<&MediaResolver<'_>>,
) -> Result<Vec<u8>, AppError> {
    validate_document(doc)?;

    let numbering_reg = NumberingRegistry::collect(doc);
    let hyperlink_reg = HyperlinkRegistry::collect(doc);
    let media_reg = MediaRegistry::collect_with_resolver(doc, resolver)?;
    let hf_reg = HeaderFooterRegistry::collect(doc)?;
    let include_numbering = !numbering_reg.is_empty();

    let content_types = build_content_types_xml(include_numbering, &media_reg, &hf_reg)?;
    let root_rels = build_root_rels_xml()?;
    let core_props = build_core_props_xml(&doc.metadata)?;
    let app_props = build_app_props_xml()?;
    let styles_xml = build_styles_xml()?;
    let doc_rels = build_document_rels_xml(include_numbering, &hyperlink_reg, &media_reg, &hf_reg)?;
    let document_xml =
        build_document_xml(doc, &numbering_reg, &hyperlink_reg, &media_reg, &hf_reg)?;

    let cursor = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(cursor);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let stored_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

    write_zip_part(&mut zip, "[Content_Types].xml", &content_types, opts)?;
    write_zip_part(&mut zip, "_rels/.rels", &root_rels, opts)?;
    write_zip_part(&mut zip, "docProps/core.xml", &core_props, opts)?;
    write_zip_part(&mut zip, "docProps/app.xml", &app_props, opts)?;
    write_zip_part(&mut zip, "word/styles.xml", &styles_xml, opts)?;
    if include_numbering {
        let numbering_xml = build_numbering_xml(&numbering_reg)?;
        write_zip_part(&mut zip, "word/numbering.xml", &numbering_xml, opts)?;
    }
    for hdr in hf_reg.headers() {
        write_zip_part(&mut zip, &hdr.zip_path, &hdr.xml, opts)?;
    }
    for ftr in hf_reg.footers() {
        write_zip_part(&mut zip, &ftr.zip_path, &ftr.xml, opts)?;
    }
    write_zip_part(&mut zip, "word/_rels/document.xml.rels", &doc_rels, opts)?;
    write_zip_part(&mut zip, "word/document.xml", &document_xml, opts)?;

    for item in media_reg.items() {
        write_zip_bytes(&mut zip, &item.zip_path, &item.bytes, stored_opts)?;
    }

    let finished = zip.finish().map_err(|err| {
        AppError::internal_with_details("Failed to finalize .docx ZIP archive", err.to_string())
    })?;
    Ok(finished.into_inner())
}

/// Writes `doc` atomically to `path` using a sibling temporary file, `sync_all()`, and `rename`.
pub fn write_atomic_docx(doc: &KaghazDocument, path: &Path) -> Result<(), AppError> {
    write_atomic_docx_with_resolver(doc, path, None)
}

/// Writes `doc` atomically to `path`, resolving any `kaghaz-media://` URIs via `resolver`.
pub fn write_atomic_docx_with_resolver(
    doc: &KaghazDocument,
    path: &Path,
    resolver: Option<&MediaResolver<'_>>,
) -> Result<(), AppError> {
    let bytes = assemble_docx_bytes_with_resolver(doc, resolver)?;
    write_bytes_atomically(&bytes, path, |tmp, dst| fs::rename(tmp, dst))
}

/// Internal atomic write helper parameterized by commit function for failure-cleanup testing.
pub(crate) fn write_bytes_atomically<F>(
    bytes: &[u8],
    target_path: &Path,
    commit_fn: F,
) -> Result<(), AppError>
where
    F: FnOnce(&Path, &Path) -> std::io::Result<()>,
{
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

    let tmp_path: PathBuf = parent.join(format!(".kaghaz-tmp-{}.docx", Uuid::new_v4()));

    let write_res: Result<(), AppError> = (|| {
        let mut file = File::create(&tmp_path).map_err(|err| {
            AppError::io_with_details(
                format!("Failed to create temporary file '{}'", tmp_path.display()),
                err.to_string(),
            )
        })?;
        file.write_all(bytes).map_err(|err| {
            AppError::io_with_details("Failed writing temporary .docx payload", err.to_string())
        })?;
        file.sync_all().map_err(|err| {
            AppError::io_with_details("Failed syncing temporary .docx file", err.to_string())
        })?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = commit_fn(&tmp_path, target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::io_with_details(
            format!("Failed to commit .docx file '{}'", target_path.display()),
            err.to_string(),
        ));
    }

    Ok(())
}

fn write_zip_part(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    path: &str,
    content: &str,
    opts: SimpleFileOptions,
) -> Result<(), AppError> {
    write_zip_bytes(zip, path, content.as_bytes(), opts)
}

fn write_zip_bytes(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    path: &str,
    bytes: &[u8],
    opts: SimpleFileOptions,
) -> Result<(), AppError> {
    zip.start_file(path, opts).map_err(|err| {
        AppError::internal_with_details(format!("Failed starting ZIP part '{path}'"), err.to_string())
    })?;
    zip.write_all(bytes).map_err(|err| {
        AppError::internal_with_details(format!("Failed writing ZIP part '{path}'"), err.to_string())
    })?;
    Ok(())
}
