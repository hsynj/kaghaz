//! Tauri v2 command handlers and session state.

pub mod document_cmds;
pub mod state;

pub use document_cmds::{new_document, open_docx, save_docx};
pub use state::SessionState;
