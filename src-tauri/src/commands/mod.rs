//! Tauri v2 command handlers and session state.

pub mod document_cmds;
pub mod recovery_cmds;
pub mod state;

pub use document_cmds::{new_document, open_docx, save_docx, take_pending_open_path};
pub use recovery_cmds::{
    delete_recovery_snapshot, list_recovery_snapshots, load_recovery_snapshot,
    save_recovery_snapshot,
};
pub use state::SessionState;
