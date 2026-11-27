//! Inline AST nodes, bidirectional text direction, and run formatting.

use serde::{Deserialize, Serialize};

/// Normalized 6-digit RGB hex string with leading `#`, e.g. `"#1E293B"`.
pub type HexColor = String;

/// Paragraph, section, list, or inline run base text direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextDirection {
    Ltr,
    Rtl,
    #[default]
    Auto,
}

/// Logical (`start`/`end`) and physical (`left`/`right`) paragraph or table alignments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextAlignment {
    #[default]
    Start,
    Center,
    End,
    Left,
    Right,
    Justify,
}

/// Underline decoration style mapped to OOXML `<w:u w:val="..."/>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum UnderlineStyle {
    #[default]
    None,
    Single,
    Double,
    Dotted,
    Wave,
}

/// Vertical script positioning mapped to OOXML `<w:vertAlign/>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ScriptPosition {
    #[default]
    Normal,
    Superscript,
    Subscript,
}

/// Formatting properties applied to an inline text run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRunStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<UnderlineStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strikethrough: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<ScriptPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cs_font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<TextDirection>,
}

/// Styled span of UTF-8 text (preserving `U+200C` ZWNJ and whitespace).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRun {
    pub text: String,
    pub style: TextRunStyle,
}

/// Inline external or internal hyperlink containing styled text runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperlinkInline {
    pub href: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    pub runs: Vec<TextRun>,
}

/// Inline embedded raster image represented as a base64 Data URI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInline {
    pub data_uri: String,
    pub mime_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_twips: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_twips: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
}

/// Discriminated union of inline nodes inside paragraphs, headings, and list items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum InlineNode {
    Text(TextRun),
    Hyperlink(HyperlinkInline),
    Image(ImageInline),
    HardBreak,
    Tab,
}
