use kaghaz_lib::document_model::{
    BlockNode, DocumentMetadata, InlineNode, KAGHAZ_SCHEMA_VERSION, KaghazDocument, ListBlock,
    ListItem, ListKind, ListNumberFormat, PageOrientation, PageSetup, PageSizePreset,
    ParagraphBlock, ParagraphStyle, Section, TableBlock, TableCell, TableProps, TableRow,
    TextAlignment, TextDirection, TextRun, TextRunStyle,
};
use kaghaz_lib::docx_parser::parse_docx_bytes;
use kaghaz_lib::docx_writer::{write_docx_bytes, write_docx_path};
use kaghaz_lib::error::AppErrorCode;
use pretty_assertions::assert_eq;
use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::HashSet;
use std::io::{Cursor, Read};
use tempfile::TempDir;
use zip::ZipArchive;

fn verify_xml_well_formed(entry_name: &str, xml_content: &str) {
    let mut reader = Reader::from_str(xml_content);
    reader.config_mut().trim_text(false);

    let mut buf = Vec::new();
    let mut stack: Vec<Vec<u8>> = Vec::new();
    let mut saw_root = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                saw_root = true;
                stack.push(e.name().as_ref().to_vec());
            }
            Ok(Event::Empty(_)) => {
                saw_root = true;
            }
            Ok(Event::End(e)) => {
                let end_name = e.name().as_ref().to_vec();
                let open = stack.pop().unwrap_or_else(|| {
                    panic!(
                        "{entry_name}: unexpected closing tag </{}>",
                        String::from_utf8_lossy(&end_name)
                    )
                });
                assert_eq!(
                    open,
                    end_name,
                    "{entry_name}: mismatched closing tag </{}> for <{}>",
                    String::from_utf8_lossy(&end_name),
                    String::from_utf8_lossy(&open),
                );
            }
            Ok(Event::Eof) => break,
            Err(err) => panic!("{entry_name}: XML parse error: {err}"),
            _ => {}
        }
        buf.clear();
    }

    assert!(saw_root, "{entry_name}: XML missing root element");
    assert!(
        stack.is_empty(),
        "{entry_name}: unclosed XML tags at EOF: {:?}",
        stack
            .iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect::<Vec<_>>()
    );
}

fn read_part(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> String {
    let mut f = archive
        .by_name(name)
        .unwrap_or_else(|err| panic!("missing archive part {name}: {err}"));
    let mut out = String::new();
    f.read_to_string(&mut out)
        .unwrap_or_else(|err| panic!("non-UTF8 part {name}: {err}"));
    out
}

fn build_rich_bidi_document() -> KaghazDocument {
    KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata {
            title: Some("آزمایش نویسنده کاغذ".to_string()),
            author: Some("Hydrogen QA".to_string()),
            language: Some("fa-IR".to_string()),
            ..DocumentMetadata::default()
        },
        sections: vec![Section {
            id: "sec-1".to_string(),
            page_setup: PageSetup::from_preset(
                PageSizePreset::A4,
                PageOrientation::Portrait,
                TextDirection::Rtl,
            ),
            blocks: vec![
                BlockNode::Paragraph(ParagraphBlock {
                    id: "p-bidi".to_string(),
                    style: ParagraphStyle {
                        direction: TextDirection::Auto,
                        alignment: TextAlignment::Start,
                        ..ParagraphStyle::default()
                    },
                    inlines: vec![
                        InlineNode::Text(TextRun {
                            text: "  من به خانه می‌روم  ".to_string(),
                            style: TextRunStyle {
                                bold: Some(true),
                                italic: Some(true),
                                font_family: Some("Inter".to_string()),
                                cs_font_family: Some("Vazirmatn".to_string()),
                                font_size_pt: Some(14.0),
                                color: Some("#0F172A".to_string()),
                                direction: Some(TextDirection::Rtl),
                                ..TextRunStyle::default()
                            },
                        }),
                        InlineNode::Text(TextRun {
                            text: "double  space".to_string(),
                            style: TextRunStyle {
                                font_family: Some("Inter".to_string()),
                                cs_font_family: Some("Vazirmatn".to_string()),
                                font_size_pt: Some(12.0),
                                direction: Some(TextDirection::Ltr),
                                ..TextRunStyle::default()
                            },
                        }),
                    ],
                }),
                BlockNode::List(ListBlock {
                    id: "l-1".to_string(),
                    list_id: "1".to_string(),
                    kind: ListKind::Ordered,
                    number_format: Some(ListNumberFormat::Persian),
                    start_index: Some(1),
                    direction: TextDirection::Rtl,
                    items: vec![ListItem {
                        id: "li-1".to_string(),
                        paragraph_style: ParagraphStyle {
                            direction: TextDirection::Rtl,
                            ..ParagraphStyle::default()
                        },
                        inlines: vec![InlineNode::Text(TextRun {
                            text: "مورد آزمایشی".to_string(),
                            style: TextRunStyle::default(),
                        })],
                        children: vec![],
                    }],
                }),
                BlockNode::Table(TableBlock {
                    id: "t-1".to_string(),
                    props: TableProps {
                        bidi_visual: true,
                        alignment: TextAlignment::Start,
                        column_widths_twips: vec![4500, 4500],
                        borders: None,
                    },
                    rows: vec![TableRow {
                        id: "r-1".to_string(),
                        is_header: true,
                        height_twips: None,
                        cells: vec![
                            TableCell {
                                id: "c-1".to_string(),
                                is_header: true,
                                col_span: 1,
                                row_span: 1,
                                width_twips: Some(4500),
                                vertical_align: None,
                                background_color: Some("#F1F5F9".to_string()),
                                borders: None,
                                padding_twips: None,
                                blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                    id: "cp-1".to_string(),
                                    style: ParagraphStyle::default(),
                                    inlines: vec![InlineNode::Text(TextRun {
                                        text: "سرستون".to_string(),
                                        style: TextRunStyle::default(),
                                    })],
                                })],
                            },
                            TableCell {
                                id: "c-2".to_string(),
                                is_header: true,
                                col_span: 1,
                                row_span: 1,
                                width_twips: Some(4500),
                                vertical_align: None,
                                background_color: None,
                                borders: None,
                                padding_twips: None,
                                blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                    id: "cp-2".to_string(),
                                    style: ParagraphStyle::default(),
                                    inlines: vec![],
                                })],
                            },
                        ],
                    }],
                }),
            ],
        }],
    }
}

#[test]
fn writer_emits_all_expected_well_formed_ooxml_parts_and_complex_script_tags() {
    let doc = build_rich_bidi_document();
    let bytes = write_docx_bytes(&doc).expect("write_docx_bytes succeeds");

    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).expect("valid ZIP archive");
    let mut parts = HashSet::new();

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).expect("zip entry");
        let name = entry.name().to_string();
        parts.insert(name.clone());
        let mut content = String::new();
        entry.read_to_string(&mut content).expect("UTF-8 XML");
        verify_xml_well_formed(&name, &content);
    }

    for required in [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/core.xml",
        "docProps/app.xml",
        "word/styles.xml",
        "word/numbering.xml",
        "word/_rels/document.xml.rels",
        "word/document.xml",
    ] {
        assert!(
            parts.contains(required),
            "missing required part {required}; present: {parts:?}"
        );
    }

    let doc_xml = read_part(&mut archive, "word/document.xml");
    assert!(doc_xml.contains("<w:bidi/>"));
    assert!(doc_xml.contains("<w:b/>") && doc_xml.contains("<w:bCs/>"));
    assert!(doc_xml.contains("<w:i/>") && doc_xml.contains("<w:iCs/>"));
    assert!(doc_xml.contains(r#"<w:sz w:val="28"/>"#));
    assert!(doc_xml.contains(r#"<w:szCs w:val="28"/>"#));
    assert!(doc_xml.contains(r#"<w:rFonts w:ascii="Inter" w:hAnsi="Inter" w:cs="Vazirmatn"/>"#));
    assert!(doc_xml.contains("<w:rtl/>"));
    assert!(doc_xml.contains("<w:bidiVisual/>"));
    assert!(doc_xml.contains(r#"xml:space="preserve""#));
    assert!(doc_xml.contains("می\u{200c}روم"));

    let numbering_xml = read_part(&mut archive, "word/numbering.xml");
    assert!(numbering_xml.contains(r#"<w:numFmt w:val="hindiNumbers"/>"#));
}

#[test]
fn writer_omits_numbering_part_when_document_has_no_lists() {
    let doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Ltr);
    let bytes = write_docx_bytes(&doc).expect("write blank doc");
    let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).expect("valid ZIP");
    assert!(archive.by_name("word/numbering.xml").is_err());
    assert!(archive.by_name("word/document.xml").is_ok());
}

#[test]
fn writer_rejects_invalid_schema_version_and_invalid_hex_color() {
    let bad_schema = KaghazDocument {
        schema_version: 2,
        ..Default::default()
    };
    let err_schema = write_docx_bytes(&bad_schema).unwrap_err();
    assert_eq!(err_schema.code(), AppErrorCode::UnsupportedSchema);

    let mut bad_color = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Ltr);
    bad_color.sections[0].blocks = vec![BlockNode::Paragraph(ParagraphBlock {
        id: "p-bad".to_string(),
        style: ParagraphStyle::default(),
        inlines: vec![InlineNode::Text(TextRun {
            text: "Invalid hex".to_string(),
            style: TextRunStyle {
                color: Some("#ZZZ".to_string()),
                ..TextRunStyle::default()
            },
        })],
    })];
    let err_color = write_docx_bytes(&bad_color).unwrap_err();
    assert_eq!(err_color.code(), AppErrorCode::ValidationError);

    let bad_empty_sections = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata::default(),
        sections: vec![],
    };
    let err_sections = write_docx_bytes(&bad_empty_sections).unwrap_err();
    assert_eq!(err_sections.code(), AppErrorCode::ValidationError);
}

#[test]
fn write_docx_path_performs_atomic_save_without_leftover_temp_files() {
    let doc = build_rich_bidi_document();
    let dir = TempDir::new().expect("tempdir");
    let target = dir.path().join("atomic_save.docx");

    // Initial write + overwrite existing file
    write_docx_path(&doc, &target).expect("initial write_docx_path");
    assert!(target.exists());
    write_docx_path(&doc, &target).expect("overwrite write_docx_path");

    let saved_bytes = std::fs::read(&target).expect("read saved docx");
    let reparsed = parse_docx_bytes(&saved_bytes).expect("parse saved docx");
    assert_eq!(reparsed.sections[0].blocks.len(), 3);

    let leftovers: Vec<_> = std::fs::read_dir(dir.path())
        .expect("read_dir")
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".kaghaz-tmp-")
        })
        .collect();
    assert!(
        leftovers.is_empty(),
        "unexpected temp files left behind: {leftovers:?}"
    );
}
