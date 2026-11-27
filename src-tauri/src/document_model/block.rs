//! Block-level AST nodes: paragraphs, headings, lists, and top-level BlockNode union.

use serde::{Deserialize, Serialize};

use super::inline::{InlineNode, TextAlignment, TextDirection};
use super::table::TableBlock;

/// Paragraph line spacing configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum LineSpacing {
    #[serde(rename_all = "camelCase")]
    Multiple { factor: f32 },
    #[serde(rename_all = "camelCase")]
    Exact { twips: u32 },
    #[serde(rename_all = "camelCase")]
    AtLeast { twips: u32 },
}

impl Default for LineSpacing {
    fn default() -> Self {
        Self::Multiple { factor: 1.15 }
    }
}

/// Paragraph spacing before/after and line height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphSpacing {
    pub before_twips: u32,
    pub after_twips: u32,
    pub line: LineSpacing,
}

impl Default for ParagraphSpacing {
    fn default() -> Self {
        Self {
            before_twips: 0,
            after_twips: 160,
            line: LineSpacing::default(),
        }
    }
}

/// Logical paragraph indentation in twips.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphIndent {
    pub start_twips: i32,
    pub end_twips: i32,
    pub first_line_twips: i32,
}

/// Paragraph and heading layout properties.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphStyle {
    pub direction: TextDirection,
    pub alignment: TextAlignment,
    pub spacing: ParagraphSpacing,
    pub indent: ParagraphIndent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_next: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_lines: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_break_before: Option<bool>,
}

/// Standard paragraph block node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphBlock {
    pub id: String,
    pub style: ParagraphStyle,
    pub inlines: Vec<InlineNode>,
}

/// Heading block node (levels `1..=6`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadingBlock {
    pub id: String,
    /// Valid range: `1..=6` (validated by `validate_document`).
    pub level: u8,
    pub style: ParagraphStyle,
    pub inlines: Vec<InlineNode>,
}

/// List category (unordered bullet vs ordered numbering).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ListKind {
    Bullet,
    Ordered,
}

/// Numbering format for ordered lists (including Persian numerals `۱, ۲, ۳`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ListNumberFormat {
    #[default]
    Decimal,
    Persian,
    LowerLetter,
    UpperLetter,
    LowerRoman,
    UpperRoman,
}

/// Single list item containing inline content and optional nested sub-lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListItem {
    pub id: String,
    pub paragraph_style: ParagraphStyle,
    pub inlines: Vec<InlineNode>,
    pub children: Vec<ListBlock>,
}

/// Hierarchical list block normalized from OOXML `(numId, ilvl)` paragraphs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListBlock {
    pub id: String,
    pub list_id: String,
    pub kind: ListKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_format: Option<ListNumberFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_index: Option<u32>,
    pub direction: TextDirection,
    pub items: Vec<ListItem>,
}

/// Discriminated union of all block-level AST nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BlockNode {
    Paragraph(ParagraphBlock),
    Heading(HeadingBlock),
    List(ListBlock),
    Table(TableBlock),
}
