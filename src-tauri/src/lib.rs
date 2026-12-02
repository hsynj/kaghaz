pub mod commands;
pub mod document_model;
pub mod docx_parser;
pub mod docx_writer;
pub mod error;
pub mod pdf_export;

use tauri::Manager;

use document_model::KAGHAZ_MEDIA_SCHEME;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(commands::SessionState::default())
        .register_uri_scheme_protocol(KAGHAZ_MEDIA_SCHEME, |ctx, request| {
            let media_id = request
                .uri()
                .path()
                .trim_start_matches('/')
                .split(['?', '#'])
                .next()
                .unwrap_or("")
                .trim_matches('/');

            let state = ctx.app_handle().state::<commands::SessionState>();
            if !media_id.is_empty()
                && let Some((mime_type, bytes)) = state.get_media(media_id)
            {
                return tauri::http::Response::builder()
                    .status(200)
                    .header("Content-Type", mime_type)
                    .header("Access-Control-Allow-Origin", "*")
                    .header("Cache-Control", "public, max-age=31536000, immutable")
                    .body(bytes)
                    .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()));
            }

            tauri::http::Response::builder()
                .status(404)
                .header("Content-Type", "text/plain; charset=utf-8")
                .header("Access-Control-Allow-Origin", "*")
                .body(b"Media not found".to_vec())
                .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::document_cmds::new_document,
            commands::document_cmds::open_docx,
            commands::document_cmds::save_docx,
            commands::document_cmds::export_pdf,
            commands::recovery_cmds::save_recovery_snapshot,
            commands::recovery_cmds::list_recovery_snapshots,
            commands::recovery_cmds::load_recovery_snapshot,
            commands::recovery_cmds::delete_recovery_snapshot,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
