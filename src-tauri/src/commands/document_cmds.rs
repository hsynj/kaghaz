//! Async Tauri v2 IPC commands for creating, opening, and saving `.docx` documents.

use std::path::{Path, PathBuf};
use tauri::Emitter;
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::document_model::{
    DOCX_LOAD_PROGRESS_EVENT, Document, DocumentSession, KaghazDocument, LoadProgressPayload,
    PageSizePreset, SaveDocumentRequest, SaveDocumentResponse, TextDirection, validate_document,
};
use crate::docx_parser::parse_docx_path_with_media_store;
use crate::docx_writer::write_docx_path_with_media;
use crate::error::AppError;

use super::state::SessionState;

const DEFAULT_UNTITLED_NAME: &str = "Untitled.docx";

/// Atomically takes and clears any pending `.docx` path captured from CLI / OS file association at startup.
#[tauri::command]
pub fn take_pending_open_path(state: tauri::State<'_, SessionState>) -> Option<String> {
    state.take_pending_open_path()
}

/// Creates a new blank document session with optional paper preset and direction.
#[tauri::command]
pub async fn new_document(
    preset: Option<PageSizePreset>,
    default_direction: Option<TextDirection>,
    state: tauri::State<'_, SessionState>,
) -> Result<DocumentSession, AppError> {
    Ok(create_new_session(preset, default_direction, &state))
}

/// Opens a `.docx` file from disk (or prompts a native file picker when `path` is `None`).
#[tauri::command]
pub async fn open_docx(
    app: tauri::AppHandle,
    path: Option<String>,
    state: tauri::State<'_, SessionState>,
) -> Result<Option<DocumentSession>, AppError> {
    let resolved_path = match path.filter(|p| !p.trim().is_empty()) {
        Some(raw) => PathBuf::from(raw),
        None => {
            let dialog_app = app.clone();
            let picked = tauri::async_runtime::spawn_blocking(move || {
                dialog_app
                    .dialog()
                    .file()
                    .set_title("Open Word Document")
                    .add_filter("Word Document", &["docx"])
                    .blocking_pick_file()
            })
            .await
            .map_err(|err| {
                AppError::internal_with_details("Open file dialog task failed", err.to_string())
            })?;

            match picked {
                Some(fp) => file_path_to_pathbuf(fp)?,
                None => return Ok(None),
            }
        }
    };

    let target_for_parse = resolved_path.clone();
    let emit_app = app.clone();
    let (document, media_entries) = tauri::async_runtime::spawn_blocking(move || {
        parse_docx_path_with_media_store(&target_for_parse, |stage, percent, detail| {
            let _ = emit_app.emit(
                DOCX_LOAD_PROGRESS_EVENT,
                LoadProgressPayload {
                    stage,
                    percent,
                    detail: Some(detail),
                },
            );
        })
    })
    .await
    .map_err(|err| {
        AppError::internal_with_details("Background .docx parser task failed", err.to_string())
    })??;

    state.replace_media(media_entries);
    Ok(Some(record_opened_session(resolved_path, document, &state)))
}

/// Validates and atomically writes a `KaghazDocument` to `.docx` (prompting Save As if `file_path` is `None`).
#[tauri::command]
pub async fn save_docx(
    app: tauri::AppHandle,
    request: SaveDocumentRequest,
    state: tauri::State<'_, SessionState>,
) -> Result<SaveDocumentResponse, AppError> {
    validate_document(&request.document)?;

    let resolved_path = match request.file_path.filter(|p| !p.trim().is_empty()) {
        Some(raw) => ensure_docx_extension(PathBuf::from(raw)),
        None => {
            let picked = tauri::async_runtime::spawn_blocking(move || {
                app.dialog()
                    .file()
                    .set_title("Save Word Document")
                    .set_file_name(DEFAULT_UNTITLED_NAME)
                    .add_filter("Word Document", &["docx"])
                    .blocking_save_file()
            })
            .await
            .map_err(|err| {
                AppError::internal_with_details("Save file dialog task failed", err.to_string())
            })?;

            match picked {
                Some(fp) => ensure_docx_extension(file_path_to_pathbuf(fp)?),
                None => {
                    return Ok(SaveDocumentResponse {
                        saved: false,
                        file_path: None,
                        file_name: None,
                    });
                }
            }
        }
    };

    let doc = request.document;
    let target_for_write = resolved_path.clone();
    let state_clone = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        write_docx_path_with_media(&doc, &target_for_write, &|media_id| {
            state_clone.get_media(media_id)
        })
    })
    .await
    .map_err(|err| {
        AppError::internal_with_details("Background .docx writer task failed", err.to_string())
    })??;

    Ok(record_saved_session(resolved_path, &state))
}

/// Compiles a `Document` AST to a native PDF via embedded Typst and writes it atomically to `output_path`.
#[tauri::command]
pub async fn export_pdf(
    state: tauri::State<'_, SessionState>,
    doc: Document,
    output_path: String,
) -> Result<String, String> {
    let trimmed_path = output_path.trim().to_string();
    if trimmed_path.is_empty() {
        return Err("Export PDF failed: output path cannot be empty".to_string());
    }

    let state_clone = state.inner().clone();
    let written_path = tauri::async_runtime::spawn_blocking(move || {
        crate::pdf_export::export_document_to_pdf_path(
            &doc,
            Path::new(&trimmed_path),
            Some(&|media_id| state_clone.get_media(media_id)),
        )
    })
    .await
    .map_err(|err| format!("Background PDF export task failed: {err}"))?
    .map_err(|app_err| {
        let payload = app_err.to_payload();
        match payload.details {
            Some(details) if !details.trim().is_empty() => {
                format!("{}: {details}", payload.message)
            }
            _ => payload.message,
        }
    })?;

    Ok(written_path.to_string_lossy().into_owned())
}

pub(crate) fn create_new_session(
    preset: Option<PageSizePreset>,
    default_direction: Option<TextDirection>,
    state: &SessionState,
) -> DocumentSession {
    let document = KaghazDocument::new_blank(
        preset.unwrap_or(PageSizePreset::A4),
        default_direction.unwrap_or(TextDirection::Auto),
    );
    state.set_active_path(None);
    state.clear_media();
    DocumentSession {
        file_path: None,
        file_name: DEFAULT_UNTITLED_NAME.to_string(),
        document,
    }
}

fn record_opened_session(
    path: PathBuf,
    document: KaghazDocument,
    state: &SessionState,
) -> DocumentSession {
    let session = DocumentSession {
        file_path: Some(path.to_string_lossy().into_owned()),
        file_name: extract_file_name(&path),
        document,
    };
    state.set_active_path(Some(path));
    session
}

fn record_saved_session(path: PathBuf, state: &SessionState) -> SaveDocumentResponse {
    let file_name = extract_file_name(&path);
    let file_path = path.to_string_lossy().into_owned();
    state.set_active_path(Some(path));
    SaveDocumentResponse {
        saved: true,
        file_path: Some(file_path),
        file_name: Some(file_name),
    }
}

fn extract_file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_UNTITLED_NAME)
        .to_string()
}

fn ensure_docx_extension(mut path: PathBuf) -> PathBuf {
    let has_docx = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"));
    if !has_docx {
        path.set_extension("docx");
    }
    path
}

fn file_path_to_pathbuf(fp: FilePath) -> Result<PathBuf, AppError> {
    fp.into_path().map_err(|err| {
        AppError::io_with_details("Selected dialog path is not a local filesystem path", err.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document_model::{
        BlockNode, ImageInline, InlineNode, ParagraphBlock, ParagraphStyle, extract_kaghaz_media_id,
    };
    use crate::docx_parser::parse_docx_path;
    use crate::error::AppErrorCode;
    use pretty_assertions::assert_eq;
    use tempfile::TempDir;

    fn open_session_from_path(
        path: &Path,
        state: &SessionState,
    ) -> Result<DocumentSession, AppError> {
        let (document, media_entries) = parse_docx_path_with_media_store(path, |_, _, _| {})?;
        state.replace_media(media_entries);
        Ok(record_opened_session(path.to_path_buf(), document, state))
    }

    fn save_session_to_path(
        path: &Path,
        document: &KaghazDocument,
        state: &SessionState,
    ) -> Result<SaveDocumentResponse, AppError> {
        let final_path = ensure_docx_extension(path.to_path_buf());
        write_docx_path_with_media(document, &final_path, &|media_id| state.get_media(media_id))?;
        Ok(record_saved_session(final_path, state))
    }

    #[test]
    fn creates_blank_session_and_resets_active_path() {
        let state = SessionState::default();
        state.set_active_path(Some(PathBuf::from("/tmp/previous.docx")));

        let session = create_new_session(
            Some(PageSizePreset::Letter),
            Some(TextDirection::Rtl),
            &state,
        );

        assert_eq!(session.file_path, None);
        assert_eq!(session.file_name, "Untitled.docx");
        assert_eq!(
            session.document.sections[0].page_setup.preset,
            PageSizePreset::Letter
        );
        assert_eq!(
            session.document.sections[0].page_setup.default_direction,
            TextDirection::Rtl
        );
        assert_eq!(state.active_path(), None);
    }

    #[test]
    fn saves_and_reopens_docx_updating_session_state() {
        let state = SessionState::default();
        let dir = TempDir::new().expect("tempdir");
        let target = dir.path().join("report");

        let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Rtl);
        doc.metadata.title = Some("گزارش تست".to_string());

        let save_res = save_session_to_path(&target, &doc, &state).expect("save succeeds");
        assert!(save_res.saved);
        assert_eq!(save_res.file_name.as_deref(), Some("report.docx"));
        assert!(state.active_path().is_some());
        assert_eq!(state.opened_count(), 1);

        let saved_path = PathBuf::from(save_res.file_path.expect("saved path present"));
        let reopened = open_session_from_path(&saved_path, &state).expect("reopen succeeds");
        assert_eq!(reopened.file_name, "report.docx");
        assert_eq!(reopened.document.metadata.title.as_deref(), Some("گزارش تست"));
        assert_eq!(state.opened_count(), 2);
    }

    #[test]
    fn opening_corrupted_file_returns_structured_app_error() {
        let state = SessionState::default();
        let dir = TempDir::new().expect("tempdir");
        let bad_path = dir.path().join("corrupted.docx");
        std::fs::write(&bad_path, b"not-a-zip").expect("write corrupted bytes");

        let err = open_session_from_path(&bad_path, &state).unwrap_err();
        assert_eq!(err.code(), AppErrorCode::InvalidZip);
    }

    #[test]
    fn opens_embedded_images_via_kaghaz_media_protocol_and_roundtrips_losslessly_on_save() {
        const PNG_1X1_DATA_URI: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

        let state = SessionState::default();
        let dir = TempDir::new().expect("tempdir");
        let initial_path = dir.path().join("with_image.docx");
        let resaved_path = dir.path().join("resaved_image.docx");

        let mut initial_doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Ltr);
        initial_doc.sections[0].blocks = vec![BlockNode::Paragraph(ParagraphBlock {
            id: "p-img".to_string(),
            style: ParagraphStyle::default(),
            inlines: vec![InlineNode::Image(ImageInline {
                data_uri: PNG_1X1_DATA_URI.to_string(),
                mime_type: "image/png".to_string(),
                width_twips: Some(3000),
                height_twips: Some(2000),
                alt: Some("Protocol Test".to_string()),
            })],
        })];

        save_session_to_path(&initial_path, &initial_doc, &state).expect("write initial docx");

        // Open via SessionState: must emit kaghaz-media://localhost/<id> instead of inline Base64
        let opened = open_session_from_path(&initial_path, &state).expect("open session");
        let BlockNode::Paragraph(p) = &opened.document.sections[0].blocks[0] else {
            panic!("expected paragraph");
        };
        let InlineNode::Image(img) = &p.inlines[0] else {
            panic!("expected image");
        };
        assert!(
            img.data_uri.starts_with("kaghaz-media://localhost/"),
            "expected kaghaz-media:// URI, got {}",
            img.data_uri
        );
        let media_id = extract_kaghaz_media_id(&img.data_uri).expect("valid media_id");
        let (stored_mime, stored_bytes) = state.get_media(media_id).expect("media stored in state");
        assert_eq!(stored_mime, "image/png");
        assert!(stored_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        // Save back to disk from the kaghaz-media:// AST and verify lossless binary .docx output
        save_session_to_path(&resaved_path, &opened.document, &state).expect("resave succeeds");
        let reparsed_inline = parse_docx_path(&resaved_path).expect("reparse saved docx");
        let BlockNode::Paragraph(p2) = &reparsed_inline.sections[0].blocks[0] else {
            panic!("expected paragraph");
        };
        let InlineNode::Image(img2) = &p2.inlines[0] else {
            panic!("expected image");
        };
        assert_eq!(img2.data_uri, PNG_1X1_DATA_URI);
        assert_eq!(img2.width_twips, Some(3000));
        assert_eq!(img2.height_twips, Some(2000));

        // Creating a new blank document clears media_store
        let _ = create_new_session(None, None, &state);
        assert!(state.get_media(media_id).is_none());
    }
}
