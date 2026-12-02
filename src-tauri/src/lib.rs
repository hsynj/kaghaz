pub mod commands;
pub mod document_model;
pub mod docx_parser;
pub mod docx_writer;
pub mod error;
pub mod pdf_export;

use std::path::PathBuf;

use tauri::Manager;

use document_model::KAGHAZ_MEDIA_SCHEME;

fn from_hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = from_hex_digit(bytes[i + 1])?;
            let lo = from_hex_digit(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Finds the first valid `.docx` file argument from CLI args or `file://` URIs and normalizes it to an absolute path.
pub fn find_pending_docx_arg<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    for arg in args {
        let raw = arg.as_ref();
        if raw.is_empty() {
            continue;
        }

        let path = if raw.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("file://")) {
            let mut rest = &raw[7..];
            if rest
                .get(..10)
                .is_some_and(|p| p.eq_ignore_ascii_case("localhost/"))
            {
                rest = &rest[9..];
            }
            let Some(decoded) = percent_decode_utf8(rest) else {
                continue;
            };
            let decoded_bytes = decoded.as_bytes();
            let path_str = if decoded_bytes.len() >= 3
                && decoded_bytes[0] == b'/'
                && decoded_bytes[1].is_ascii_alphabetic()
                && decoded_bytes[2] == b':'
            {
                &decoded[1..]
            } else {
                decoded.as_str()
            };
            PathBuf::from(path_str)
        } else {
            if raw.starts_with('-') {
                continue;
            }
            PathBuf::from(raw)
        };

        let is_docx = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"));
        if !is_docx || !path.is_file() {
            continue;
        }

        let resolved = std::path::absolute(&path).unwrap_or(path);
        return Some(resolved.to_string_lossy().into_owned());
    }

    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(commands::SessionState::default())
        .setup(|app| {
            if let Some(path) = find_pending_docx_arg(std::env::args().skip(1)) {
                app.state::<commands::SessionState>()
                    .set_pending_open_path(Some(path));
            }
            Ok(())
        })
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
            commands::document_cmds::take_pending_open_path,
            commands::recovery_cmds::save_recovery_snapshot,
            commands::recovery_cmds::list_recovery_snapshots,
            commands::recovery_cmds::load_recovery_snapshot,
            commands::recovery_cmds::delete_recovery_snapshot,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn captures_existing_raw_docx_and_ignores_missing_file() {
        let dir = TempDir::new().expect("tempdir");
        let existing = dir.path().join("report.docx");
        fs::write(&existing, b"docx-bytes").expect("write docx");
        let missing = dir.path().join("missing.docx");

        assert_eq!(
            find_pending_docx_arg([missing.to_string_lossy().as_ref()]),
            None
        );

        let captured = find_pending_docx_arg([
            missing.to_string_lossy().as_ref(),
            existing.to_string_lossy().as_ref(),
        ]);
        let expected = std::path::absolute(&existing)
            .expect("absolute path")
            .to_string_lossy()
            .into_owned();
        assert_eq!(captured, Some(expected));
    }

    #[test]
    fn resolves_file_uris_with_spaces_utf8_persian_and_localhost() {
        let dir = TempDir::new().expect("tempdir");
        let spaced_persian = dir.path().join("گزارش سلام world.docx");
        fs::write(&spaced_persian, b"docx-bytes").expect("write docx");

        let parent = dir.path().to_string_lossy();
        let uri_plain = format!(
            "file://{parent}/%DA%AF%D8%B2%D8%A7%D8%B1%D8%B4%20%D8%B3%D9%84%D8%A7%D9%85%20world.docx"
        );
        let uri_localhost = format!(
            "FILE://LocalHost{parent}/%DA%AF%D8%B2%D8%A7%D8%B1%D8%B4%20%D8%B3%D9%84%D8%A7%D9%85%20world.docx"
        );

        let expected = std::path::absolute(&spaced_persian)
            .expect("absolute path")
            .to_string_lossy()
            .into_owned();

        assert_eq!(find_pending_docx_arg([&uri_plain]), Some(expected.clone()));
        assert_eq!(find_pending_docx_arg([&uri_localhost]), Some(expected));
    }

    #[test]
    fn ignores_flags_non_docx_files_and_docx_directories_before_valid_docx() {
        let dir = TempDir::new().expect("tempdir");
        let notes = dir.path().join("notes.txt");
        fs::write(&notes, b"text").expect("write txt");

        let docx_dir = dir.path().join("folder.docx");
        fs::create_dir(&docx_dir).expect("create dir");

        let valid = dir.path().join("final.DOCX");
        fs::write(&valid, b"docx-bytes").expect("write docx");

        let captured = find_pending_docx_arg([
            "",
            "--inspect",
            "-d",
            notes.to_string_lossy().as_ref(),
            docx_dir.to_string_lossy().as_ref(),
            valid.to_string_lossy().as_ref(),
        ]);
        let expected = std::path::absolute(&valid)
            .expect("absolute path")
            .to_string_lossy()
            .into_owned();
        assert_eq!(captured, Some(expected));
    }

    #[test]
    fn session_state_take_pending_open_path_consumes_once() {
        let state = commands::SessionState::default();
        assert_eq!(state.take_pending_open_path(), None);

        state.set_pending_open_path(Some("/tmp/sample.docx".to_string()));
        assert_eq!(
            state.take_pending_open_path(),
            Some("/tmp/sample.docx".to_string())
        );
        assert_eq!(state.take_pending_open_path(), None);
    }
}
