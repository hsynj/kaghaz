//! Root `KaghazDocument`, metadata, constructors, and IPC payload contracts.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::block::{BlockNode, ParagraphBlock, ParagraphStyle};
use super::inline::TextDirection;
use super::section::{PageOrientation, PageSetup, PageSizePreset, Section};

/// Current Canonical AST schema version.
pub const KAGHAZ_SCHEMA_VERSION: u32 = 1;

/// Document-level metadata mapped to/from `docProps/core.xml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<String>,
}

/// Root Canonical Document AST exchanged between Rust Core and the React frontend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KaghazDocument {
    pub schema_version: u32,
    pub metadata: DocumentMetadata,
    pub sections: Vec<Section>,
}

impl KaghazDocument {
    /// Creates a new blank document with one section and one empty paragraph.
    pub fn new_blank(preset: PageSizePreset, default_direction: TextDirection) -> Self {
        let paragraph_style = ParagraphStyle {
            direction: default_direction,
            ..ParagraphStyle::default()
        };

        let initial_block = BlockNode::Paragraph(ParagraphBlock {
            id: Uuid::new_v4().to_string(),
            style: paragraph_style,
            inlines: Vec::new(),
        });

        let section = Section {
            id: Uuid::new_v4().to_string(),
            page_setup: PageSetup::from_preset(
                preset,
                PageOrientation::Portrait,
                default_direction,
            ),
            blocks: vec![initial_block],
        };

        Self {
            schema_version: KAGHAZ_SCHEMA_VERSION,
            metadata: DocumentMetadata::default(),
            sections: vec![section],
        }
    }
}

impl Default for KaghazDocument {
    fn default() -> Self {
        Self::new_blank(PageSizePreset::A4, TextDirection::Auto)
    }
}

/// IPC payload returned by `new_document` and `open_docx` commands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSession {
    pub file_path: Option<String>,
    pub file_name: String,
    pub document: KaghazDocument,
}

/// IPC payload accepted by the `save_docx` command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentRequest {
    pub file_path: Option<String>,
    pub document: KaghazDocument,
}

/// IPC payload returned by the `save_docx` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentResponse {
    pub saved: bool,
    pub file_path: Option<String>,
    pub file_name: Option<String>,
}

/// Tauri event name emitted during async `.docx` parsing to drive the frontend progress modal.
pub const DOCX_LOAD_PROGRESS_EVENT: &str = "docx:load-progress";

/// Discrete stages of opening and rendering a `.docx` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadProgressStage {
    ReadingArchive,
    ParsingXml,
    Validating,
    Rendering,
}

/// Real-time progress payload emitted on `docx:load-progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadProgressPayload {
    pub stage: LoadProgressStage,
    pub percent: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}
