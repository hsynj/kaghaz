//! `.docx` (ECMA-376 OOXML) reader translating ZIP XML parts into Canonical AST (`KaghazDocument`).

pub mod document_xml;
pub mod header_footer;
pub mod list_grouper;
pub mod metadata;
pub mod numbering;
pub mod package;
pub mod relationships;
pub mod styles;

use std::collections::HashMap;
use std::path::Path;

use crate::document_model::{
    DocumentMetadata, KAGHAZ_SCHEMA_VERSION, KaghazDocument, LoadProgressStage, validate_document,
};
use crate::error::AppError;

use document_xml::{parse_document_xml_into_media_store, parse_document_xml_with_progress};
use metadata::parse_core_metadata;
use numbering::{NumberingMap, parse_numbering};
use package::{
    DocxPackageParts, read_package_from_bytes_with_progress, read_package_from_path_with_progress,
};
use relationships::{DocumentRelationships, parse_document_relationships};
use styles::{StyleSheet, parse_styles};

/// Parses an in-memory `.docx` ZIP archive into a validated `KaghazDocument`.
pub fn parse_docx_bytes(bytes: &[u8]) -> Result<KaghazDocument, AppError> {
    parse_docx_bytes_with_progress(bytes, |_, _, _| {})
}

/// Parses an in-memory `.docx` ZIP archive while emitting stage/percent progress updates.
pub fn parse_docx_bytes_with_progress<F>(
    bytes: &[u8],
    mut on_progress: F,
) -> Result<KaghazDocument, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    let parts = read_package_from_bytes_with_progress(bytes, &mut on_progress)?;
    parse_parts(parts, None, &mut on_progress)
}

/// Reads and parses a `.docx` file from disk into a validated `KaghazDocument`.
pub fn parse_docx_path(path: &Path) -> Result<KaghazDocument, AppError> {
    parse_docx_path_with_progress(path, |_, _, _| {})
}

/// Reads and parses a `.docx` file from disk while emitting stage/percent progress updates.
pub fn parse_docx_path_with_progress<F>(
    path: &Path,
    mut on_progress: F,
) -> Result<KaghazDocument, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    let parts = read_package_from_path_with_progress(path, &mut on_progress)?;
    parse_parts(parts, None, &mut on_progress)
}

/// Map of `media_id -> (mime_type, raw_bytes)` extracted during `.docx` parsing.
pub type ExtractedMediaMap = HashMap<String, (String, Vec<u8>)>;

/// Reads and parses a `.docx` file from disk, extracting binary media into a separate map
/// (`media_id -> (mime_type, bytes)`) and referencing them via `kaghaz-media://localhost/<media_id>`.
pub fn parse_docx_path_with_media_store<F>(
    path: &Path,
    mut on_progress: F,
) -> Result<(KaghazDocument, ExtractedMediaMap), AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    let parts = read_package_from_path_with_progress(path, &mut on_progress)?;
    let mut media_store = HashMap::new();
    let doc = parse_parts(parts, Some(&mut media_store), &mut on_progress)?;
    Ok((doc, media_store))
}

fn parse_parts<F>(
    mut parts: DocxPackageParts,
    protocol_media_out: Option<&mut ExtractedMediaMap>,
    on_progress: &mut F,
) -> Result<KaghazDocument, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    on_progress(
        LoadProgressStage::ParsingXml,
        22,
        "Resolving styles, numbering, and relationships...".to_string(),
    );

    let metadata = match parts.core_props_xml.as_deref() {
        Some(xml) => parse_core_metadata(xml)?,
        None => DocumentMetadata::default(),
    };

    let styles = match parts.styles_xml.as_deref() {
        Some(xml) => parse_styles(xml)?,
        None => StyleSheet::default(),
    };

    let numbering = match parts.numbering_xml.as_deref() {
        Some(xml) => parse_numbering(xml)?,
        None => NumberingMap::default(),
    };

    let relationships = match parts.document_rels_xml.as_deref() {
        Some(xml) => parse_document_relationships(xml)?,
        None => DocumentRelationships::default(),
    };

    let sections = match protocol_media_out {
        Some(media_store) => parse_document_xml_into_media_store(
            &parts.document_xml,
            &styles,
            &numbering,
            &relationships,
            &mut parts.media_parts,
            media_store,
            &parts.header_footer_parts,
            &mut *on_progress,
        )?,
        None => parse_document_xml_with_progress(
            &parts.document_xml,
            &styles,
            &numbering,
            &relationships,
            &parts.media_parts,
            &parts.header_footer_parts,
            &mut *on_progress,
        )?,
    };

    on_progress(
        LoadProgressStage::ParsingXml,
        70,
        format!("Parsed {} section(s)", sections.len()),
    );

    let doc = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata,
        sections,
    };

    on_progress(
        LoadProgressStage::Validating,
        75,
        "Validating canonical document AST...".to_string(),
    );
    validate_document(&doc)?;
    on_progress(
        LoadProgressStage::Validating,
        85,
        "Transferring document to editor...".to_string(),
    );
    Ok(doc)
}

#[cfg(test)]
#[path = "../../tests/common/mod.rs"]
mod fixture_common;

#[cfg(test)]
mod tests {
    use super::fixture_common;
    use super::*;
    use crate::document_model::{
        BlockNode, InlineNode, ListKind, ListNumberFormat, PageSizePreset, TextDirection,
    };
    use crate::error::AppErrorCode;
    use pretty_assertions::assert_eq;

    #[test]
    fn parses_minimal_ltr_fixture_into_valid_ast() {
        let bytes = fixture_common::fixture_minimal_ltr();
        let doc = parse_docx_bytes(&bytes).expect("minimal LTR fixture parses cleanly");
        assert_eq!(doc.schema_version, 1);
        assert_eq!(doc.metadata.title.as_deref(), Some("Kaghaz Minimal LTR Fixture"));
        assert_eq!(doc.metadata.language.as_deref(), Some("en-US"));
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(doc.sections[0].page_setup.preset, PageSizePreset::A4);
        assert_eq!(doc.sections[0].blocks.len(), 2);
    }

    #[test]
    fn parses_persian_bidi_mixed_fixture_preserving_zwnj_and_cs_properties() {
        let bytes = fixture_common::fixture_persian_bidi_mixed();
        let doc = parse_docx_bytes(&bytes).expect("persian bidi fixture parses cleanly");

        assert_eq!(doc.sections[0].page_setup.default_direction, TextDirection::Rtl);

        let BlockNode::Heading(h1) = &doc.sections[0].blocks[0] else {
            panic!("expected heading 1");
        };
        assert_eq!(h1.level, 1);
        assert_eq!(h1.style.direction, TextDirection::Rtl);

        let InlineNode::Text(h1_run) = &h1.inlines[0] else {
            panic!("expected heading text run");
        };
        assert!(h1_run.text.contains("واژه\u{200c}پرداز"));
        assert_eq!(h1_run.style.cs_font_family.as_deref(), Some("Vazirmatn"));
        assert_eq!(h1_run.style.direction, Some(TextDirection::Rtl));

        let BlockNode::Paragraph(p) = &doc.sections[0].blocks[1] else {
            panic!("expected body paragraph");
        };
        assert_eq!(p.style.direction, TextDirection::Rtl);
        assert_eq!(p.inlines.len(), 3);

        let InlineNode::Text(r0) = &p.inlines[0] else {
            panic!("expected first Persian run");
        };
        assert!(r0.text.contains("می\u{200c}روم"));
        assert_eq!(r0.style.font_size_pt, Some(14.0));
        assert_eq!(r0.style.cs_font_family.as_deref(), Some("Vazirmatn"));
        assert_eq!(r0.style.direction, Some(TextDirection::Rtl));

        let InlineNode::Text(r1) = &p.inlines[1] else {
            panic!("expected embedded English run");
        };
        assert_eq!(r1.text, "Rust + Tauri v2");
        assert_eq!(r1.style.font_family.as_deref(), Some("Inter"));
        assert_eq!(r1.style.font_size_pt, Some(12.0));
    }

    #[test]
    fn parses_rich_formatting_headings_and_hyperlinks() {
        let bytes = fixture_common::fixture_rich_formatting_headings();
        let doc = parse_docx_bytes(&bytes).expect("rich formatting fixture parses cleanly");

        let blocks = &doc.sections[0].blocks;
        assert_eq!(blocks.len(), 4);

        match &blocks[0] {
            BlockNode::Heading(h) => assert_eq!(h.level, 1),
            other => panic!("expected Heading1, got {other:?}"),
        }
        match &blocks[1] {
            BlockNode::Heading(h) => assert_eq!(h.level, 2),
            other => panic!("expected Heading2, got {other:?}"),
        }
        match &blocks[2] {
            BlockNode::Heading(h) => assert_eq!(h.level, 3),
            other => panic!("expected Heading3, got {other:?}"),
        }

        let BlockNode::Paragraph(p) = &blocks[3] else {
            panic!("expected rich paragraph");
        };
        let has_hyperlink = p.inlines.iter().any(|inline| match inline {
            InlineNode::Hyperlink(link) => {
                link.href == "https://kaghaz.dev/docs"
                    && link.tooltip.as_deref() == Some("Kaghaz Documentation")
                    && link.runs.first().is_some_and(|r| r.text == "Kaghaz Docs")
            }
            _ => false,
        });
        assert!(has_hyperlink, "hyperlink with resolved rels target expected");
    }

    #[test]
    fn parses_lists_and_rtl_merged_tables() {
        let bytes = fixture_common::fixture_lists_and_tables();
        let doc = parse_docx_bytes(&bytes).expect("lists and tables fixture parses cleanly");

        let blocks = &doc.sections[0].blocks;
        assert_eq!(blocks.len(), 3);

        let BlockNode::List(bullets) = &blocks[0] else {
            panic!("expected bullet list");
        };
        assert_eq!(bullets.kind, ListKind::Bullet);
        assert_eq!(bullets.items.len(), 1);
        assert_eq!(bullets.items[0].children.len(), 1);
        assert_eq!(bullets.items[0].children[0].kind, ListKind::Bullet);

        let BlockNode::List(persian_list) = &blocks[1] else {
            panic!("expected persian ordered list");
        };
        assert_eq!(persian_list.kind, ListKind::Ordered);
        assert_eq!(persian_list.number_format, Some(ListNumberFormat::Persian));
        assert_eq!(persian_list.items.len(), 2);
        assert_eq!(persian_list.items[0].children.len(), 1);

        let BlockNode::Table(table) = &blocks[2] else {
            panic!("expected RTL table");
        };
        assert!(table.props.bidi_visual);
        assert_eq!(table.props.column_widths_twips, vec![3000, 3000, 3000]);
        assert_eq!(table.rows.len(), 3);
        assert!(table.rows[0].is_header);
        assert_eq!(
            table.rows[0].cells[0].background_color.as_deref(),
            Some("#F1F5F9")
        );
        // Row 1 cell 0 has gridSpan=2, cell 1 has vMerge=restart (row_span collapsed to 2)
        assert_eq!(table.rows[1].cells[0].col_span, 2);
        assert_eq!(table.rows[1].cells[1].row_span, 2);
        // Row 2's vMerge=continue cell was collapsed into Row 1 cell 1
        assert_eq!(table.rows[2].cells.len(), 2);
    }

    #[test]
    fn returns_structured_app_errors_on_corrupted_fixtures() {
        let corrupted = fixture_common::fixture_corrupted_archives();

        let err1 = parse_docx_bytes(&corrupted.truncated_non_zip).unwrap_err();
        assert_eq!(err1.code(), AppErrorCode::InvalidZip);

        let err2 = parse_docx_bytes(&corrupted.missing_document_xml).unwrap_err();
        assert_eq!(err2.code(), AppErrorCode::MissingPart);

        let err3 = parse_docx_bytes(&corrupted.malformed_xml).unwrap_err();
        assert_eq!(err3.code(), AppErrorCode::MalformedOoxml);
    }

    #[test]
    fn emits_monotonic_load_progress_events() {
        let bytes = fixture_common::fixture_persian_bidi_mixed();
        let mut events: Vec<(LoadProgressStage, u8)> = Vec::new();
        let doc = parse_docx_bytes_with_progress(&bytes, |stage, pct, _detail| {
            events.push((stage, pct));
        })
        .expect("parses with progress");

        assert!(!doc.sections.is_empty());
        assert!(
            events.iter().any(|(s, _)| *s == LoadProgressStage::ReadingArchive),
            "expected ReadingArchive stage"
        );
        assert!(
            events.iter().any(|(s, _)| *s == LoadProgressStage::ParsingXml),
            "expected ParsingXml stage"
        );
        assert!(
            events.iter().any(|(s, _)| *s == LoadProgressStage::Validating),
            "expected Validating stage"
        );
        assert_eq!(events.last().map(|(_, pct)| *pct), Some(85));
        for pair in events.windows(2) {
            assert!(
                pair[0].1 <= pair[1].1,
                "progress percent must be monotonically non-decreasing: {events:?}"
            );
        }
    }
}
