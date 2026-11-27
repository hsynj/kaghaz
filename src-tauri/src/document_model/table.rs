//! Table AST structures: borders, padding, rows, cells, and BiDi visual layout.

use serde::{Deserialize, Serialize};

use super::block::BlockNode;
use super::inline::{HexColor, TextAlignment};

/// OOXML border line style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum BorderStyle {
    None,
    #[default]
    Single,
    Double,
    Dashed,
    Dotted,
}

/// Single border edge specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BorderSpec {
    pub style: BorderStyle,
    pub size_eighth_pt: u32,
    pub color: HexColor,
}

/// Table-level outer and inner grid borders.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableBorders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside_horizontal: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside_vertical: Option<BorderSpec>,
}

/// Cell-level border overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellBorders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<BorderSpec>,
}

/// Cell internal padding in twips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellPadding {
    pub top_twips: u32,
    pub right_twips: u32,
    pub bottom_twips: u32,
    pub left_twips: u32,
}

/// Vertical alignment inside a table cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VerticalAlignment {
    Top,
    Center,
    Bottom,
}

/// Table-wide layout properties (`<w:tblPr>` + `<w:tblGrid>`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableProps {
    pub bidi_visual: bool,
    pub alignment: TextAlignment,
    pub column_widths_twips: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borders: Option<TableBorders>,
}

/// Individual table cell containing at least one block node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableCell {
    pub id: String,
    pub is_header: bool,
    pub col_span: u32,
    pub row_span: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_twips: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_align: Option<VerticalAlignment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borders: Option<CellBorders>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding_twips: Option<CellPadding>,
    pub blocks: Vec<BlockNode>,
}

/// Single row in a table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRow {
    pub id: String,
    pub is_header: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_twips: Option<u32>,
    pub cells: Vec<TableCell>,
}

/// Top-level table block node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableBlock {
    pub id: String,
    pub props: TableProps,
    pub rows: Vec<TableRow>,
}
