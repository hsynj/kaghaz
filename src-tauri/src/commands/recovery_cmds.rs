//! Atomic crash-recovery snapshot store under `app_local_data_dir/recovery`.

use std::fs::{self, File};
use std::io::{BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::Manager;
use uuid::Uuid;

use crate::document_model::KaghazDocument;

const MAX_SNAPSHOT_ID_LEN: usize = 128;

/// Full crash-recovery snapshot persisted as `<recovery_dir>/<id>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoverySnapshot {
    pub id: String,
    #[serde(default)]
    pub original_path: Option<String>,
    pub title: String,
    pub updated_at: u64,
    pub document: KaghazDocument,
}

/// Lightweight recovery snapshot metadata returned when listing available snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryMeta {
    pub id: String,
    #[serde(default)]
    pub original_path: Option<String>,
    pub title: String,
    pub updated_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_modified_at: Option<u64>,
}

/// Wire projection used to read snapshot headers without deserializing `document`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotHeaderWire {
    id: String,
    #[serde(default)]
    original_path: Option<String>,
    title: String,
    updated_at: u64,
}

/// Validates a snapshot identifier against path traversal and unsafe filename characters.
pub fn validate_snapshot_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("Snapshot ID must not be empty".to_string());
    }
    if id.len() > MAX_SNAPSHOT_ID_LEN {
        return Err(format!(
            "Snapshot ID exceeds maximum length of {MAX_SNAPSHOT_ID_LEN} characters"
        ));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "Invalid snapshot ID '{id}': only ASCII alphanumeric characters, '-', and '_' are allowed"
        ));
    }
    Ok(())
}

/// Resolves the app-local recovery directory (`<app_local_data_dir>/recovery`).
pub fn resolve_recovery_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|dir| dir.join("recovery"))
        .map_err(|err| format!("Failed to resolve app local data directory: {err}"))
}

fn now_epoch_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn file_modified_at_millis(path: &str) -> Option<u64> {
    let modified = fs::metadata(path).and_then(|meta| meta.modified()).ok()?;
    let duration = modified.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(duration.as_millis()).ok()
}

/// Writes a snapshot to `<recovery_dir>/<id>.json` atomically using a sibling temp file,
/// `sync_all()`, and `commit_fn`. Cleans up the temp file on any write/sync/commit error.
pub(crate) fn write_snapshot_atomically_with_commit<F>(
    recovery_dir: &Path,
    snapshot: &RecoverySnapshot,
    commit_fn: F,
) -> Result<(), String>
where
    F: FnOnce(&Path, &Path) -> std::io::Result<()>,
{
    validate_snapshot_id(&snapshot.id)?;

    fs::create_dir_all(recovery_dir).map_err(|err| {
        format!(
            "Failed to create recovery directory '{}': {err}",
            recovery_dir.display()
        )
    })?;

    let bytes = serde_json::to_vec(snapshot)
        .map_err(|err| format!("Failed to serialize recovery snapshot '{}': {err}", snapshot.id))?;

    let tmp_path = recovery_dir.join(format!(".recovery-tmp-{}.json", Uuid::new_v4()));
    let target_path = recovery_dir.join(format!("{}.json", snapshot.id));

    let write_res: Result<(), String> = (|| {
        let mut file = File::create(&tmp_path).map_err(|err| {
            format!(
                "Failed to create temporary recovery file '{}': {err}",
                tmp_path.display()
            )
        })?;
        file.write_all(&bytes)
            .map_err(|err| format!("Failed to write recovery snapshot '{}': {err}", snapshot.id))?;
        file.sync_all()
            .map_err(|err| format!("Failed to sync recovery snapshot '{}': {err}", snapshot.id))?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = commit_fn(&tmp_path, &target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Failed to commit recovery snapshot '{}': {err}",
            target_path.display()
        ));
    }

    Ok(())
}

/// Saves a recovery snapshot atomically inside `recovery_dir`.
pub fn save_snapshot_in_dir(
    recovery_dir: &Path,
    id: &str,
    original_path: Option<String>,
    title: String,
    doc: KaghazDocument,
    updated_at: u64,
) -> Result<(), String> {
    validate_snapshot_id(id)?;

    let snapshot = RecoverySnapshot {
        id: id.to_string(),
        original_path,
        title,
        updated_at,
        document: doc,
    };

    write_snapshot_atomically_with_commit(recovery_dir, &snapshot, |tmp, dst| fs::rename(tmp, dst))
}

/// Lists recovery snapshot metadata in `recovery_dir`, sorted newest-first (`updated_at` desc, `id` asc).
pub fn list_snapshots_in_dir(recovery_dir: &Path) -> Result<Vec<RecoveryMeta>, String> {
    if !recovery_dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(recovery_dir).map_err(|err| {
        format!(
            "Failed to read recovery directory '{}': {err}",
            recovery_dir.display()
        )
    })?;

    let mut metas = Vec::new();
    for entry_res in entries {
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if file_name.starts_with('.') || !file_name.ends_with(".json") {
            continue;
        }

        let Ok(file) = File::open(&path) else {
            continue;
        };
        let Ok(header) = serde_json::from_reader::<_, SnapshotHeaderWire>(BufReader::new(file))
        else {
            continue;
        };
        if validate_snapshot_id(&header.id).is_err() {
            continue;
        }

        let original_modified_at = header
            .original_path
            .as_deref()
            .and_then(file_modified_at_millis);

        metas.push(RecoveryMeta {
            id: header.id,
            original_path: header.original_path,
            title: header.title,
            updated_at: header.updated_at,
            original_modified_at,
        });
    }

    metas.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.id.cmp(&b.id))
    });

    Ok(metas)
}

/// Loads a full recovery snapshot by `id` from `recovery_dir`.
pub fn load_snapshot_in_dir(recovery_dir: &Path, id: &str) -> Result<RecoverySnapshot, String> {
    validate_snapshot_id(id)?;

    let path = recovery_dir.join(format!("{id}.json"));
    let file = File::open(&path).map_err(|err| {
        format!(
            "Failed to open recovery snapshot '{}': {err}",
            path.display()
        )
    })?;

    serde_json::from_reader(BufReader::new(file)).map_err(|err| {
        format!(
            "Failed to parse recovery snapshot '{}': {err}",
            path.display()
        )
    })
}

/// Deletes a recovery snapshot by `id` from `recovery_dir`; succeeds if already absent.
pub fn delete_snapshot_in_dir(recovery_dir: &Path, id: &str) -> Result<(), String> {
    validate_snapshot_id(id)?;

    let path = recovery_dir.join(format!("{id}.json"));
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!(
            "Failed to delete recovery snapshot '{}': {err}",
            path.display()
        )),
    }
}

/// Atomically persists a recovery snapshot for the active document.
#[tauri::command]
pub async fn save_recovery_snapshot(
    app: tauri::AppHandle,
    id: String,
    original_path: Option<String>,
    title: String,
    doc: KaghazDocument,
) -> Result<(), String> {
    validate_snapshot_id(&id)?;
    let recovery_dir = resolve_recovery_dir(&app)?;
    let updated_at = now_epoch_millis();

    tauri::async_runtime::spawn_blocking(move || {
        save_snapshot_in_dir(&recovery_dir, &id, original_path, title, doc, updated_at)
    })
    .await
    .map_err(|err| format!("Recovery snapshot save task failed: {err}"))?
}

/// Lists all valid crash-recovery snapshots sorted newest-first.
#[tauri::command]
pub async fn list_recovery_snapshots(app: tauri::AppHandle) -> Result<Vec<RecoveryMeta>, String> {
    let recovery_dir = resolve_recovery_dir(&app)?;

    tauri::async_runtime::spawn_blocking(move || list_snapshots_in_dir(&recovery_dir))
        .await
        .map_err(|err| format!("Recovery snapshot list task failed: {err}"))?
}

/// Loads a full crash-recovery snapshot by identifier.
#[tauri::command]
pub async fn load_recovery_snapshot(
    app: tauri::AppHandle,
    id: String,
) -> Result<RecoverySnapshot, String> {
    validate_snapshot_id(&id)?;
    let recovery_dir = resolve_recovery_dir(&app)?;

    tauri::async_runtime::spawn_blocking(move || load_snapshot_in_dir(&recovery_dir, &id))
        .await
        .map_err(|err| format!("Recovery snapshot load task failed: {err}"))?
}

/// Deletes a crash-recovery snapshot by identifier (idempotent if missing).
#[tauri::command]
pub async fn delete_recovery_snapshot(app: tauri::AppHandle, id: String) -> Result<(), String> {
    validate_snapshot_id(&id)?;
    let recovery_dir = resolve_recovery_dir(&app)?;

    tauri::async_runtime::spawn_blocking(move || delete_snapshot_in_dir(&recovery_dir, &id))
        .await
        .map_err(|err| format!("Recovery snapshot delete task failed: {err}"))?
}

#[cfg(test)]
mod tests {
    use std::io;

    use pretty_assertions::assert_eq;
    use tempfile::TempDir;

    use crate::document_model::{
        BlockNode, PageSizePreset, ParagraphBlock, ParagraphStyle, TextDirection, TextRun,
        TextRunStyle,
    };

    use super::*;

    fn sample_bidi_document(text: &str) -> KaghazDocument {
        let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Rtl);
        doc.metadata.title = Some(text.to_string());
        doc.sections[0].blocks[0] = BlockNode::Paragraph(ParagraphBlock {
            id: "para-1".to_string(),
            style: ParagraphStyle {
                direction: TextDirection::Rtl,
                ..ParagraphStyle::default()
            },
            inlines: vec![crate::document_model::InlineNode::Text(TextRun {
                text: text.to_string(),
                style: TextRunStyle {
                    direction: Some(TextDirection::Rtl),
                    ..TextRunStyle::default()
                },
            })],
        });
        doc
    }

    #[test]
    fn save_load_roundtrip_without_and_with_original_path_and_bidi_text() {
        let temp_dir = TempDir::new().expect("create temp recovery dir");
        let recovery_dir = temp_dir.path().join("recovery");

        let doc_untitled = sample_bidi_document("پیش\u{200c}نویس فارسی با Kaghaz");
        save_snapshot_in_dir(
            &recovery_dir,
            "doc_untitled-1",
            None,
            "پیش\u{200c}نویس بدون نام".to_string(),
            doc_untitled.clone(),
            1_700_000_000_100,
        )
        .expect("save untitled snapshot");

        let raw_untitled =
            fs::read_to_string(recovery_dir.join("doc_untitled-1.json")).expect("read raw json");
        assert!(
            raw_untitled.contains("\"originalPath\":null"),
            "originalPath must serialize explicitly as null when None: {raw_untitled}"
        );

        let loaded_untitled =
            load_snapshot_in_dir(&recovery_dir, "doc_untitled-1").expect("load untitled snapshot");
        assert_eq!(
            loaded_untitled,
            RecoverySnapshot {
                id: "doc_untitled-1".to_string(),
                original_path: None,
                title: "پیش\u{200c}نویس بدون نام".to_string(),
                updated_at: 1_700_000_000_100,
                document: doc_untitled,
            }
        );

        let original_file = temp_dir.path().join("گزارش-نهایی.docx");
        fs::write(&original_file, b"docx-placeholder").expect("write original file");
        let original_path_str = original_file.to_string_lossy().into_owned();

        let doc_saved = sample_bidi_document("متن رسمی فارسی همراه با English 2026");
        save_snapshot_in_dir(
            &recovery_dir,
            "doc-with_path-2",
            Some(original_path_str.clone()),
            "گزارش نهایی".to_string(),
            doc_saved.clone(),
            1_700_000_000_200,
        )
        .expect("save snapshot with original path");

        let loaded_saved =
            load_snapshot_in_dir(&recovery_dir, "doc-with_path-2").expect("load saved snapshot");
        assert_eq!(
            loaded_saved,
            RecoverySnapshot {
                id: "doc-with_path-2".to_string(),
                original_path: Some(original_path_str),
                title: "گزارش نهایی".to_string(),
                updated_at: 1_700_000_000_200,
                document: doc_saved,
            }
        );
    }

    #[test]
    fn simulated_crash_during_commit_preserves_prior_snapshot_and_cleans_temp_files() {
        let temp_dir = TempDir::new().expect("create temp recovery dir");
        let recovery_dir = temp_dir.path();

        let original_doc = sample_bidi_document("نسخه پایدار اول");
        save_snapshot_in_dir(
            recovery_dir,
            "stable-doc",
            None,
            "نسخه اول".to_string(),
            original_doc.clone(),
            1000,
        )
        .expect("save initial snapshot");

        let updated_snapshot = RecoverySnapshot {
            id: "stable-doc".to_string(),
            original_path: Some("/tmp/updated.docx".to_string()),
            title: "نسخه خراب\u{200c}شده".to_string(),
            updated_at: 2000,
            document: sample_bidi_document("نسخه دوم که نباید جایگزین شود"),
        };

        let err = write_snapshot_atomically_with_commit(recovery_dir, &updated_snapshot, |_, _| {
            Err(io::Error::other("simulated power loss during rename"))
        })
        .expect_err("commit failure must return Err");
        assert!(err.contains("Failed to commit recovery snapshot"));

        let loaded = load_snapshot_in_dir(recovery_dir, "stable-doc")
            .expect("prior snapshot must remain readable");
        assert_eq!(loaded.title, "نسخه اول");
        assert_eq!(loaded.updated_at, 1000);
        assert_eq!(loaded.original_path, None);
        assert_eq!(loaded.document, original_doc);

        let leftover_temps: Vec<String> = fs::read_dir(recovery_dir)
            .expect("read recovery dir")
            .filter_map(|res| res.ok())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with(".recovery-tmp-"))
            .collect();
        assert!(
            leftover_temps.is_empty(),
            "expected no leftover temp files, found: {leftover_temps:?}"
        );
    }

    #[test]
    fn list_snapshots_sorts_newest_first_ignores_junk_and_populates_original_modified_at() {
        let temp_dir = TempDir::new().expect("create temp dir");
        let recovery_dir = temp_dir.path().join("recovery");
        fs::create_dir_all(&recovery_dir).expect("create recovery dir");

        let original_file = temp_dir.path().join("source.docx");
        fs::write(&original_file, b"original-bytes").expect("write source file");
        let original_path_str = original_file.to_string_lossy().into_owned();
        let expected_modified =
            file_modified_at_millis(&original_path_str).expect("source file mtime");

        save_snapshot_in_dir(
            &recovery_dir,
            "snap-b",
            None,
            "Older B".to_string(),
            sample_bidi_document("B"),
            1_000,
        )
        .expect("save snap-b");
        save_snapshot_in_dir(
            &recovery_dir,
            "snap-a",
            Some(original_path_str.clone()),
            "Same Time A".to_string(),
            sample_bidi_document("A"),
            1_000,
        )
        .expect("save snap-a");
        save_snapshot_in_dir(
            &recovery_dir,
            "snap-newest",
            Some("/nonexistent/missing.docx".to_string()),
            "Newest".to_string(),
            sample_bidi_document("Newest"),
            5_000,
        )
        .expect("save snap-newest");

        // Noise that must be gracefully ignored
        fs::write(recovery_dir.join(".recovery-tmp-1234.json"), b"{}").expect("write temp file");
        fs::write(recovery_dir.join(".hidden.json"), b"{}").expect("write hidden file");
        fs::write(recovery_dir.join("notes.txt"), b"not json").expect("write txt file");
        fs::write(recovery_dir.join("corrupted.json"), b"{broken json").expect("write corrupt json");
        fs::create_dir_all(recovery_dir.join("subdir.json")).expect("create subdir");

        let listed = list_snapshots_in_dir(&recovery_dir).expect("list snapshots");
        assert_eq!(
            listed,
            vec![
                RecoveryMeta {
                    id: "snap-newest".to_string(),
                    original_path: Some("/nonexistent/missing.docx".to_string()),
                    title: "Newest".to_string(),
                    updated_at: 5_000,
                    original_modified_at: None,
                },
                RecoveryMeta {
                    id: "snap-a".to_string(),
                    original_path: Some(original_path_str),
                    title: "Same Time A".to_string(),
                    updated_at: 1_000,
                    original_modified_at: Some(expected_modified),
                },
                RecoveryMeta {
                    id: "snap-b".to_string(),
                    original_path: None,
                    title: "Older B".to_string(),
                    updated_at: 1_000,
                    original_modified_at: None,
                },
            ]
        );
    }

    #[test]
    fn list_snapshots_returns_empty_when_directory_missing() {
        let temp_dir = TempDir::new().expect("create temp dir");
        let missing_dir = temp_dir.path().join("does-not-exist");

        let listed = list_snapshots_in_dir(&missing_dir).expect("missing dir should return empty");
        assert!(listed.is_empty());
    }

    #[test]
    fn delete_snapshot_removes_existing_and_is_idempotent_when_absent() {
        let temp_dir = TempDir::new().expect("create temp dir");
        let recovery_dir = temp_dir.path();

        save_snapshot_in_dir(
            recovery_dir,
            "to-delete",
            None,
            "Delete Me".to_string(),
            sample_bidi_document("حذف"),
            42,
        )
        .expect("save snapshot");
        assert!(recovery_dir.join("to-delete.json").exists());

        delete_snapshot_in_dir(recovery_dir, "to-delete").expect("delete existing snapshot");
        assert!(!recovery_dir.join("to-delete.json").exists());

        delete_snapshot_in_dir(recovery_dir, "to-delete")
            .expect("deleting already absent snapshot should succeed");
        delete_snapshot_in_dir(recovery_dir, "never-existed")
            .expect("deleting non-existent snapshot should succeed");
    }

    #[test]
    fn invalid_snapshot_ids_are_rejected() {
        let temp_dir = TempDir::new().expect("create temp dir");
        let recovery_dir = temp_dir.path();
        let too_long = "a".repeat(129);

        for bad_id in ["", "../evil", "foo/bar", "foo\\bar", "a.b", "id space", &too_long] {
            assert!(
                validate_snapshot_id(bad_id).is_err(),
                "expected '{bad_id}' to be rejected"
            );
            assert!(
                save_snapshot_in_dir(
                    recovery_dir,
                    bad_id,
                    None,
                    "Bad".to_string(),
                    KaghazDocument::default(),
                    1,
                )
                .is_err()
            );
            assert!(load_snapshot_in_dir(recovery_dir, bad_id).is_err());
            assert!(delete_snapshot_in_dir(recovery_dir, bad_id).is_err());
        }

        let max_valid = "a".repeat(128);
        assert!(validate_snapshot_id(&max_valid).is_ok());
        assert!(validate_snapshot_id("doc_123-ABC").is_ok());
    }
}
