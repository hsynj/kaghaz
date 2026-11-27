//! Semantic and structural validation for `KaghazDocument`.

use crate::error::AppError;

use super::block::{BlockNode, LineSpacing, ListBlock, ParagraphStyle};
use super::document::{KAGHAZ_SCHEMA_VERSION, KaghazDocument};
use super::inline::{InlineNode, TextRunStyle};
use super::table::{BorderSpec, TableBlock};

/// Custom Tauri URI scheme serving extracted `.docx` binary media without Base64 IPC bloat.
pub const KAGHAZ_MEDIA_SCHEME: &str = "kaghaz-media";

/// Extracts `<media_id>` from `kaghaz-media://localhost/<media_id>` (or Windows `http(s)://kaghaz-media.localhost/<media_id>`).
pub fn extract_kaghaz_media_id(uri: &str) -> Option<&str> {
    let rest = uri
        .strip_prefix("kaghaz-media://localhost/")
        .or_else(|| uri.strip_prefix("http://kaghaz-media.localhost/"))
        .or_else(|| uri.strip_prefix("https://kaghaz-media.localhost/"))
        .or_else(|| uri.strip_prefix("kaghaz-media://"))?;
    let id = rest.split(['?', '#']).next()?.trim_matches('/');
    if id.is_empty() { None } else { Some(id) }
}

/// Returns `true` when `uri` is either a valid Base64 Data URI or a `kaghaz-media://` URI.
pub fn is_valid_image_uri(uri: &str) -> bool {
    (uri.starts_with("data:") && uri.contains(";base64,"))
        || extract_kaghaz_media_id(uri).is_some()
}

/// Returns `true` when `color` is an exact `#RRGGBB` 6-digit hex color string.
pub fn is_valid_hex_color(color: &str) -> bool {
    let bytes = color.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

/// Validates a `KaghazDocument` against all `SCHEMA_CONTRACT.md` invariants.
pub fn validate_document(doc: &KaghazDocument) -> Result<(), AppError> {
    if doc.schema_version != KAGHAZ_SCHEMA_VERSION {
        return Err(AppError::unsupported_schema_with_details(
            format!("Unsupported document schemaVersion {}", doc.schema_version),
            format!("Expected schemaVersion {}", KAGHAZ_SCHEMA_VERSION),
        ));
    }

    if doc.sections.is_empty() {
        return Err(AppError::validation(
            "Document must contain at least one section",
        ));
    }

    for (sec_idx, section) in doc.sections.iter().enumerate() {
        if section.id.trim().is_empty() {
            return Err(AppError::validation(format!(
                "Section at index {sec_idx} has an empty id"
            )));
        }

        let ps = &section.page_setup;
        if ps.width_twips == 0 || ps.height_twips == 0 {
            return Err(AppError::validation(format!(
                "Section '{}' must have positive page dimensions",
                section.id
            )));
        }

        let horizontal_margins = ps
            .margins
            .left_twips
            .saturating_add(ps.margins.right_twips);
        if ps.width_twips <= horizontal_margins {
            return Err(AppError::validation(format!(
                "Section '{}' page width ({}) must exceed left + right margins ({})",
                section.id, ps.width_twips, horizontal_margins
            )));
        }

        let vertical_margins = ps
            .margins
            .top_twips
            .saturating_add(ps.margins.bottom_twips);
        if ps.height_twips <= vertical_margins {
            return Err(AppError::validation(format!(
                "Section '{}' page height ({}) must exceed top + bottom margins ({})",
                section.id, ps.height_twips, vertical_margins
            )));
        }

        for block in &section.blocks {
            validate_block(block)?;
        }
    }

    Ok(())
}

fn validate_block(block: &BlockNode) -> Result<(), AppError> {
    match block {
        BlockNode::Paragraph(p) => {
            if p.id.trim().is_empty() {
                return Err(AppError::validation("ParagraphBlock id cannot be empty"));
            }
            validate_paragraph_style(&p.style)?;
            validate_inlines(&p.inlines)?;
        }
        BlockNode::Heading(h) => {
            if h.id.trim().is_empty() {
                return Err(AppError::validation("HeadingBlock id cannot be empty"));
            }
            if !(1..=6).contains(&h.level) {
                return Err(AppError::validation_with_details(
                    format!("Invalid heading level {}", h.level),
                    format!("Heading '{}' level must be in 1..=6", h.id),
                ));
            }
            validate_paragraph_style(&h.style)?;
            validate_inlines(&h.inlines)?;
        }
        BlockNode::List(list) => validate_list(list)?,
        BlockNode::Table(table) => validate_table(table)?,
    }
    Ok(())
}

fn validate_paragraph_style(style: &ParagraphStyle) -> Result<(), AppError> {
    match style.spacing.line {
        LineSpacing::Multiple { factor } => {
            if !factor.is_finite() || factor <= 0.0 {
                return Err(AppError::validation(
                    "LineSpacing::Multiple factor must be finite and greater than 0",
                ));
            }
        }
        LineSpacing::Exact { twips } | LineSpacing::AtLeast { twips } => {
            if twips == 0 {
                return Err(AppError::validation(
                    "LineSpacing exact/atLeast twips must be greater than 0",
                ));
            }
        }
    }
    Ok(())
}

fn validate_inlines(inlines: &[InlineNode]) -> Result<(), AppError> {
    for inline in inlines {
        match inline {
            InlineNode::Text(run) => validate_run_style(&run.style)?,
            InlineNode::Hyperlink(link) => {
                if link.href.trim().is_empty() {
                    return Err(AppError::validation("HyperlinkInline href cannot be empty"));
                }
                for run in &link.runs {
                    validate_run_style(&run.style)?;
                }
            }
            InlineNode::Image(img) => {
                if !is_valid_image_uri(&img.data_uri) {
                    return Err(AppError::validation(
                        "ImageInline dataUri must be a valid base64 Data URI or kaghaz-media:// URI",
                    ));
                }
                if !img.mime_type.starts_with("image/") {
                    return Err(AppError::validation(format!(
                        "ImageInline mimeType '{}' must start with 'image/'",
                        img.mime_type
                    )));
                }
                if img.width_twips == Some(0) || img.height_twips == Some(0) {
                    return Err(AppError::validation(
                        "ImageInline widthTwips and heightTwips must be greater than 0 when set",
                    ));
                }
            }
            InlineNode::HardBreak | InlineNode::Tab => {}
        }
    }
    Ok(())
}

fn validate_run_style(style: &TextRunStyle) -> Result<(), AppError> {
    if let Some(color) = &style.color {
        validate_hex(color, "TextRunStyle.color")?;
    }
    if let Some(bg) = &style.background_color {
        validate_hex(bg, "TextRunStyle.backgroundColor")?;
    }
    if let Some(size) = style.font_size_pt
        && (!size.is_finite() || size <= 0.0) {
            return Err(AppError::validation(
                "TextRunStyle.fontSizePt must be finite and greater than 0",
            ));
        }
    Ok(())
}

fn validate_list(list: &ListBlock) -> Result<(), AppError> {
    if list.id.trim().is_empty() || list.list_id.trim().is_empty() {
        return Err(AppError::validation(
            "ListBlock id and listId cannot be empty",
        ));
    }
    for item in &list.items {
        if item.id.trim().is_empty() {
            return Err(AppError::validation("ListItem id cannot be empty"));
        }
        validate_paragraph_style(&item.paragraph_style)?;
        validate_inlines(&item.inlines)?;
        for child in &item.children {
            validate_list(child)?;
        }
    }
    Ok(())
}

fn validate_table(table: &TableBlock) -> Result<(), AppError> {
    if table.id.trim().is_empty() {
        return Err(AppError::validation("TableBlock id cannot be empty"));
    }

    if let Some(borders) = &table.props.borders {
        for (name, spec) in [
            ("top", &borders.top),
            ("right", &borders.right),
            ("bottom", &borders.bottom),
            ("left", &borders.left),
            ("insideHorizontal", &borders.inside_horizontal),
            ("insideVertical", &borders.inside_vertical),
        ] {
            if let Some(b) = spec {
                validate_border(b, &format!("TableBorders.{name}"))?;
            }
        }
    }

    for row in &table.rows {
        if row.id.trim().is_empty() {
            return Err(AppError::validation("TableRow id cannot be empty"));
        }
        for cell in &row.cells {
            if cell.id.trim().is_empty() {
                return Err(AppError::validation("TableCell id cannot be empty"));
            }
            if cell.col_span == 0 || cell.row_span == 0 {
                return Err(AppError::validation(format!(
                    "TableCell '{}' colSpan and rowSpan must be >= 1",
                    cell.id
                )));
            }
            if cell.blocks.is_empty() {
                return Err(AppError::validation(format!(
                    "TableCell '{}' must contain at least one BlockNode",
                    cell.id
                )));
            }
            if let Some(bg) = &cell.background_color {
                validate_hex(bg, "TableCell.backgroundColor")?;
            }
            if let Some(borders) = &cell.borders {
                for (name, spec) in [
                    ("top", &borders.top),
                    ("right", &borders.right),
                    ("bottom", &borders.bottom),
                    ("left", &borders.left),
                ] {
                    if let Some(b) = spec {
                        validate_border(b, &format!("CellBorders.{name}"))?;
                    }
                }
            }
            for block in &cell.blocks {
                validate_block(block)?;
            }
        }
    }
    Ok(())
}

fn validate_border(border: &BorderSpec, context: &str) -> Result<(), AppError> {
    validate_hex(&border.color, &format!("{context}.color"))
}

fn validate_hex(value: &str, field_name: &str) -> Result<(), AppError> {
    if !is_valid_hex_color(value) {
        return Err(AppError::validation_with_details(
            format!("Invalid hex color '{value}' in {field_name}"),
            "Expected 6-digit #RRGGBB hex color string",
        ));
    }
    Ok(())
}
