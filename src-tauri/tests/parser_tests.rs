mod common;

use common::{
    fixture_corrupted_archives, fixture_lists_and_tables, fixture_minimal_ltr,
    fixture_persian_bidi_mixed, fixture_rich_formatting_headings, write_fixture_to_tempdir,
};
use kaghaz_lib::document_model::{
    BlockNode, InlineNode, KaghazDocument, ListBlock, ListKind, ListNumberFormat, PageSizePreset,
    TableBlock, TextDirection, UnderlineStyle, validate_document,
};
use kaghaz_lib::docx_parser::{parse_docx_bytes, parse_docx_path};
use kaghaz_lib::error::AppErrorCode;
use pretty_assertions::assert_eq;
use std::path::Path;

fn strip_list_ids(list: &mut ListBlock) {
    list.id.clear();
    for item in &mut list.items {
        item.id.clear();
        for child in &mut item.children {
            strip_list_ids(child);
        }
    }
}

fn strip_table_ids(table: &mut TableBlock) {
    table.id.clear();
    for row in &mut table.rows {
        row.id.clear();
        for cell in &mut row.cells {
            cell.id.clear();
            for block in &mut cell.blocks {
                strip_block_ids(block);
            }
        }
    }
}

fn strip_block_ids(block: &mut BlockNode) {
    match block {
        BlockNode::Paragraph(p) => p.id.clear(),
        BlockNode::Heading(h) => h.id.clear(),
        BlockNode::List(l) => strip_list_ids(l),
        BlockNode::Table(t) => strip_table_ids(t),
    }
}

fn normalize_generated_ids(mut doc: KaghazDocument) -> KaghazDocument {
    for section in &mut doc.sections {
        section.id.clear();
        for block in &mut section.blocks {
            strip_block_ids(block);
        }
    }
    doc
}

#[test]
fn parses_and_validates_all_four_valid_fixtures_via_bytes_and_path() {
    let fixtures: [(&str, Vec<u8>); 4] = [
        ("minimal_ltr.docx", fixture_minimal_ltr()),
        ("persian_bidi_mixed.docx", fixture_persian_bidi_mixed()),
        (
            "rich_formatting_headings.docx",
            fixture_rich_formatting_headings(),
        ),
        ("lists_and_tables.docx", fixture_lists_and_tables()),
    ];

    for (name, bytes) in fixtures {
        let from_bytes = parse_docx_bytes(&bytes)
            .unwrap_or_else(|err| panic!("parse_docx_bytes failed for {name}: {err}"));
        validate_document(&from_bytes)
            .unwrap_or_else(|err| panic!("validate_document failed for {name}: {err}"));

        let (_dir, path) =
            write_fixture_to_tempdir(&bytes, name).expect("failed to write fixture to tempdir");
        let from_path = parse_docx_path(&path)
            .unwrap_or_else(|err| panic!("parse_docx_path failed for {name}: {err}"));
        assert_eq!(
            normalize_generated_ids(from_bytes),
            normalize_generated_ids(from_path),
            "bytes vs path mismatch for {name}"
        );
    }
}

#[test]
fn persian_bidi_mixed_preserves_zwnj_bidi_and_cs_font_family() {
    let bytes = fixture_persian_bidi_mixed();
    let doc = parse_docx_bytes(&bytes).expect("persian bidi mixed parses");

    assert_eq!(doc.sections[0].page_setup.preset, PageSizePreset::A4);
    assert_eq!(
        doc.sections[0].page_setup.default_direction,
        TextDirection::Rtl
    );

    let BlockNode::Heading(h1) = &doc.sections[0].blocks[0] else {
        panic!("expected Heading1 block");
    };
    assert_eq!(h1.level, 1);
    assert_eq!(h1.style.direction, TextDirection::Rtl);

    let InlineNode::Text(h1_run) = &h1.inlines[0] else {
        panic!("expected text run in heading");
    };
    assert!(h1_run.text.contains('\u{200c}'));
    assert!(h1_run.text.contains("واژه\u{200c}پرداز"));
    assert_eq!(h1_run.style.cs_font_family.as_deref(), Some("Vazirmatn"));
    assert_eq!(h1_run.style.direction, Some(TextDirection::Rtl));

    let BlockNode::Paragraph(body_para) = &doc.sections[0].blocks[1] else {
        panic!("expected body paragraph");
    };
    assert_eq!(body_para.style.direction, TextDirection::Rtl);
    assert_eq!(body_para.inlines.len(), 3);

    let InlineNode::Text(fa_run) = &body_para.inlines[0] else {
        panic!("expected first Persian text run");
    };
    assert!(fa_run.text.contains("واژه\u{200c}پرداز"));
    assert!(fa_run.text.contains("می\u{200c}روم"));
    assert_eq!(fa_run.style.cs_font_family.as_deref(), Some("Vazirmatn"));
    assert_eq!(fa_run.style.font_size_pt, Some(14.0));
    assert_eq!(fa_run.style.direction, Some(TextDirection::Rtl));

    let InlineNode::Text(en_run) = &body_para.inlines[1] else {
        panic!("expected embedded English text run");
    };
    assert_eq!(en_run.text, "Rust + Tauri v2");
    assert_eq!(en_run.style.font_family.as_deref(), Some("Inter"));
    assert_eq!(en_run.style.cs_font_family.as_deref(), Some("Vazirmatn"));
    assert_eq!(en_run.style.font_size_pt, Some(12.0));
}

#[test]
fn rich_formatting_headings_resolves_headings_marks_and_hyperlinks() {
    let bytes = fixture_rich_formatting_headings();
    let doc = parse_docx_bytes(&bytes).expect("rich formatting fixture parses");

    let blocks = &doc.sections[0].blocks;
    assert_eq!(blocks.len(), 4);

    for (idx, expected_level) in [(0usize, 1u8), (1usize, 2u8), (2usize, 3u8)] {
        let BlockNode::Heading(h) = &blocks[idx] else {
            panic!("expected heading at block {idx}");
        };
        assert_eq!(h.level, expected_level);
    }

    let BlockNode::Paragraph(p) = &blocks[3] else {
        panic!("expected rich paragraph at index 3");
    };
    assert_eq!(p.style.indent.start_twips, 720);
    assert_eq!(p.style.indent.end_twips, 360);
    assert_eq!(p.style.indent.first_line_twips, 360);

    let has_bold_colored = p.inlines.iter().any(|inline| {
        matches!(
            inline,
            InlineNode::Text(run)
                if run.style.bold == Some(true)
                    && run.style.color.as_deref() == Some("#0F172A")
        )
    });
    assert!(has_bold_colored, "expected bold #0F172A run");

    let has_italic = p.inlines.iter().any(|inline| {
        matches!(inline, InlineNode::Text(run) if run.style.italic == Some(true))
    });
    assert!(has_italic, "expected italic run");

    let has_underline = p.inlines.iter().any(|inline| {
        matches!(
            inline,
            InlineNode::Text(run) if run.style.underline == Some(UnderlineStyle::Single)
        )
    });
    assert!(has_underline, "expected single-underlined run");

    let has_strike = p.inlines.iter().any(|inline| {
        matches!(
            inline,
            InlineNode::Text(run) if run.style.strikethrough == Some(true)
        )
    });
    assert!(has_strike, "expected strikethrough run");

    let hyperlink = p
        .inlines
        .iter()
        .find_map(|inline| match inline {
            InlineNode::Hyperlink(link) => Some(link),
            _ => None,
        })
        .expect("expected resolved hyperlink inline");

    assert_eq!(hyperlink.href, "https://kaghaz.dev/docs");
    assert_eq!(hyperlink.tooltip.as_deref(), Some("Kaghaz Documentation"));
    assert_eq!(hyperlink.runs.len(), 1);
    assert_eq!(hyperlink.runs[0].text, "Kaghaz Docs");
}

#[test]
fn lists_and_tables_parses_nested_bullet_persian_lists_and_table_spans() {
    let bytes = fixture_lists_and_tables();
    let doc = parse_docx_bytes(&bytes).expect("lists and tables fixture parses");
    let blocks = &doc.sections[0].blocks;
    assert_eq!(blocks.len(), 3);

    let BlockNode::List(bullets) = &blocks[0] else {
        panic!("expected bullet list");
    };
    assert_eq!(bullets.kind, ListKind::Bullet);
    assert_eq!(bullets.items.len(), 1);
    assert_eq!(bullets.items[0].children.len(), 1);
    assert_eq!(bullets.items[0].children[0].kind, ListKind::Bullet);

    let BlockNode::List(persian) = &blocks[1] else {
        panic!("expected persian ordered list");
    };
    assert_eq!(persian.kind, ListKind::Ordered);
    assert_eq!(persian.number_format, Some(ListNumberFormat::Persian));
    assert_eq!(persian.direction, TextDirection::Rtl);
    assert_eq!(persian.items.len(), 2);
    assert_eq!(persian.items[0].children.len(), 1);
    assert_eq!(
        persian.items[0].children[0].number_format,
        Some(ListNumberFormat::Persian)
    );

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
    assert_eq!(table.rows[1].cells[0].col_span, 2);
    assert_eq!(table.rows[1].cells[1].row_span, 2);
    assert_eq!(table.rows[2].cells.len(), 2);
}

#[test]
fn corrupted_archives_return_structured_app_errors_without_panicking() {
    let corrupted = fixture_corrupted_archives();

    let err_zip = parse_docx_bytes(&corrupted.truncated_non_zip).unwrap_err();
    assert_eq!(err_zip.code(), AppErrorCode::InvalidZip);

    let err_missing = parse_docx_bytes(&corrupted.missing_document_xml).unwrap_err();
    assert_eq!(err_missing.code(), AppErrorCode::MissingPart);

    let err_xml = parse_docx_bytes(&corrupted.malformed_xml).unwrap_err();
    assert_eq!(err_xml.code(), AppErrorCode::MalformedOoxml);

    let (_dir, bad_zip_path) =
        write_fixture_to_tempdir(&corrupted.truncated_non_zip, "bad.docx").expect("tempdir");
    let err_path_zip = parse_docx_path(&bad_zip_path).unwrap_err();
    assert_eq!(err_path_zip.code(), AppErrorCode::InvalidZip);

    let missing_file_err = parse_docx_path(Path::new("/nonexistent/kaghaz_missing.docx")).unwrap_err();
    assert_eq!(missing_file_err.code(), AppErrorCode::IoError);
}
