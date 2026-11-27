//! `.docx` (ECMA-376 OOXML) generator with BiDi/Complex-Script tags and atomic save.

pub mod content_types;
pub mod document_xml;
pub mod header_footer_xml;
pub mod metadata_xml;
pub mod numbering_xml;
pub mod package;
pub mod relationships;
pub mod styles_xml;

use std::path::Path;

use crate::document_model::KaghazDocument;
use crate::error::AppError;

use package::{assemble_docx_bytes, write_atomic_docx, write_atomic_docx_with_resolver};
use relationships::MediaResolver;

/// Validates `doc` and serializes it into `.docx` ZIP archive bytes.
pub fn write_docx_bytes(doc: &KaghazDocument) -> Result<Vec<u8>, AppError> {
    assemble_docx_bytes(doc)
}

/// Validates `doc` and atomically writes it to `path` via sibling temp file + `rename`.
pub fn write_docx_path(doc: &KaghazDocument, path: &Path) -> Result<(), AppError> {
    write_atomic_docx(doc, path)
}

/// Validates `doc` and atomically writes it to `path`, resolving `kaghaz-media://` URIs via `resolver`.
pub fn write_docx_path_with_media(
    doc: &KaghazDocument,
    path: &Path,
    resolver: &MediaResolver<'_>,
) -> Result<(), AppError> {
    write_atomic_docx_with_resolver(doc, path, Some(resolver))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document_model::{
        BlockNode, BorderSpec, BorderStyle, CellPadding, HeadingBlock, HyperlinkInline,
        InlineNode, KAGHAZ_SCHEMA_VERSION, ListBlock, ListItem, ListKind, ListNumberFormat,
        PageOrientation, PageSetup, PageSizePreset, ParagraphBlock, ParagraphStyle, Section,
        TableBlock, TableBorders, TableCell, TableProps, TableRow, TextAlignment, TextDirection,
        TextRun, TextRunStyle, UnderlineStyle, VerticalAlignment,
    };
    use crate::docx_parser::parse_docx_bytes;
    use crate::error::AppErrorCode;
    use pretty_assertions::assert_eq;
    use std::io::{Cursor, Read};
    use tempfile::TempDir;
    use zip::ZipArchive;

    fn read_zip_part(bytes: &[u8], name: &str) -> String {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("valid ZIP archive");
        let mut file = archive.by_name(name).expect("expected ZIP part");
        let mut s = String::new();
        file.read_to_string(&mut s).expect("valid UTF-8");
        s
    }

    #[test]
    fn emits_paired_bidi_and_complex_script_tags_and_preserves_zwnj() {
        let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Rtl);
        doc.metadata.title = Some("گزارش کاغذ".to_string());
        doc.sections[0].blocks = vec![
            BlockNode::Paragraph(ParagraphBlock {
                id: "p-1".to_string(),
                style: ParagraphStyle {
                    direction: TextDirection::Auto,
                    alignment: TextAlignment::Start,
                    ..ParagraphStyle::default()
                },
                inlines: vec![
                    InlineNode::Text(TextRun {
                        text: "  من به خانه می‌روم ".to_string(),
                        style: TextRunStyle {
                            bold: Some(true),
                            italic: Some(true),
                            font_family: Some("Inter".to_string()),
                            cs_font_family: Some("Vazirmatn".to_string()),
                            font_size_pt: Some(14.5),
                            direction: Some(TextDirection::Rtl),
                            ..TextRunStyle::default()
                        },
                    }),
                ],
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
                                inlines: vec![],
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
        ];

        let bytes = write_docx_bytes(&doc).expect("write_docx_bytes succeeds");
        let doc_xml = read_zip_part(&bytes, "word/document.xml");

        // Auto paragraph with Persian text resolved to <w:bidi/>
        assert!(doc_xml.contains("<w:bidi/>"));
        // Paired Complex Script tags
        assert!(doc_xml.contains("<w:b/>") && doc_xml.contains("<w:bCs/>"));
        assert!(doc_xml.contains("<w:i/>") && doc_xml.contains("<w:iCs/>"));
        assert!(doc_xml.contains(r#"<w:sz w:val="29"/>"#));
        assert!(doc_xml.contains(r#"<w:szCs w:val="29"/>"#));
        assert!(doc_xml.contains(r#"<w:rFonts w:ascii="Inter" w:hAnsi="Inter" w:cs="Vazirmatn"/>"#));
        assert!(doc_xml.contains("<w:rtl/>"));
        // Leading/trailing spaces + ZWNJ preserved
        assert!(doc_xml.contains(r#"xml:space="preserve""#));
        assert!(doc_xml.contains("می\u{200c}روم"));
        // RTL table
        assert!(doc_xml.contains("<w:bidiVisual/>"));

        let parsed = parse_docx_bytes(&bytes).expect("parser reads writer output cleanly");
        assert_eq!(parsed.sections[0].blocks.len(), 2);
    }

    #[test]
    fn roundtrips_lists_hyperlinks_merged_tables_and_multi_sections() {
        let doc = KaghazDocument {
            schema_version: KAGHAZ_SCHEMA_VERSION,
            metadata: Default::default(),
            sections: vec![
                Section {
                    id: "sec-1".to_string(),
                    page_setup: PageSetup::from_preset(
                        PageSizePreset::A4,
                        PageOrientation::Portrait,
                        TextDirection::Rtl,
                    ),
                    blocks: vec![
                        BlockNode::Heading(HeadingBlock {
                            id: "h1".to_string(),
                            level: 1,
                            style: ParagraphStyle {
                                direction: TextDirection::Rtl,
                                alignment: TextAlignment::Start,
                                ..ParagraphStyle::default()
                            },
                            inlines: vec![InlineNode::Text(TextRun {
                                text: "عنوان فارسی".to_string(),
                                style: TextRunStyle {
                                    bold: Some(true),
                                    cs_font_family: Some("Vazirmatn".to_string()),
                                    font_size_pt: Some(18.0),
                                    color: Some("#0F172A".to_string()),
                                    ..TextRunStyle::default()
                                },
                            })],
                        }),
                        BlockNode::Paragraph(ParagraphBlock {
                            id: "p-link".to_string(),
                            style: ParagraphStyle {
                                direction: TextDirection::Ltr,
                                ..ParagraphStyle::default()
                            },
                            inlines: vec![
                                InlineNode::Hyperlink(HyperlinkInline {
                                    href: "https://kaghaz.dev".to_string(),
                                    tooltip: Some("Home".to_string()),
                                    runs: vec![TextRun {
                                        text: "Kaghaz".to_string(),
                                        style: TextRunStyle {
                                            underline: Some(UnderlineStyle::Single),
                                            color: Some("#2563EB".to_string()),
                                            ..TextRunStyle::default()
                                        },
                                    }],
                                }),
                                InlineNode::Tab,
                                InlineNode::HardBreak,
                            ],
                        }),
                        BlockNode::List(ListBlock {
                            id: "list-fa".to_string(),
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
                                    text: "مورد اول".to_string(),
                                    style: TextRunStyle::default(),
                                })],
                                children: vec![ListBlock {
                                    id: "list-sub".to_string(),
                                    list_id: "2".to_string(),
                                    kind: ListKind::Bullet,
                                    number_format: None,
                                    start_index: None,
                                    direction: TextDirection::Rtl,
                                    items: vec![ListItem {
                                        id: "li-sub".to_string(),
                                        paragraph_style: ParagraphStyle {
                                            direction: TextDirection::Rtl,
                                            ..ParagraphStyle::default()
                                        },
                                        inlines: vec![InlineNode::Text(TextRun {
                                            text: "زیرمورد".to_string(),
                                            style: TextRunStyle::default(),
                                        })],
                                        children: vec![],
                                    }],
                                }],
                            }],
                        }),
                        BlockNode::Table(TableBlock {
                            id: "tbl".to_string(),
                            props: TableProps {
                                bidi_visual: true,
                                alignment: TextAlignment::Center,
                                column_widths_twips: vec![3000, 3000],
                                borders: Some(TableBorders {
                                    top: Some(BorderSpec {
                                        style: BorderStyle::Single,
                                        size_eighth_pt: 4,
                                        color: "#CBD5E1".to_string(),
                                    }),
                                    ..TableBorders::default()
                                }),
                            },
                            rows: vec![
                                TableRow {
                                    id: "r1".to_string(),
                                    is_header: false,
                                    height_twips: None,
                                    cells: vec![
                                        TableCell {
                                            id: "c11".to_string(),
                                            is_header: false,
                                            col_span: 1,
                                            row_span: 2,
                                            width_twips: Some(3000),
                                            vertical_align: Some(VerticalAlignment::Center),
                                            background_color: Some("#F1F5F9".to_string()),
                                            borders: None,
                                            padding_twips: Some(CellPadding {
                                                top_twips: 60,
                                                right_twips: 100,
                                                bottom_twips: 60,
                                                left_twips: 100,
                                            }),
                                            blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                                id: "cp11".to_string(),
                                                style: ParagraphStyle::default(),
                                                inlines: vec![InlineNode::Text(TextRun {
                                                    text: "ادغام عمودی".to_string(),
                                                    style: TextRunStyle::default(),
                                                })],
                                            })],
                                        },
                                        TableCell {
                                            id: "c12".to_string(),
                                            is_header: false,
                                            col_span: 1,
                                            row_span: 1,
                                            width_twips: Some(3000),
                                            vertical_align: None,
                                            background_color: None,
                                            borders: None,
                                            padding_twips: None,
                                            blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                                id: "cp12".to_string(),
                                                style: ParagraphStyle::default(),
                                                inlines: vec![],
                                            })],
                                        },
                                    ],
                                },
                                TableRow {
                                    id: "r2".to_string(),
                                    is_header: false,
                                    height_twips: None,
                                    cells: vec![TableCell {
                                        id: "c22".to_string(),
                                        is_header: false,
                                        col_span: 1,
                                        row_span: 1,
                                        width_twips: Some(3000),
                                        vertical_align: None,
                                        background_color: None,
                                        borders: None,
                                        padding_twips: None,
                                        blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                            id: "cp22".to_string(),
                                            style: ParagraphStyle::default(),
                                            inlines: vec![],
                                        })],
                                    }],
                                },
                            ],
                        }),
                    ],
                },
                Section {
                    id: "sec-2".to_string(),
                    page_setup: PageSetup::from_preset(
                        PageSizePreset::A4,
                        PageOrientation::Landscape,
                        TextDirection::Ltr,
                    ),
                    blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                        id: "p-s2".to_string(),
                        style: ParagraphStyle {
                            direction: TextDirection::Ltr,
                            ..ParagraphStyle::default()
                        },
                        inlines: vec![InlineNode::Text(TextRun {
                            text: "Landscape section".to_string(),
                            style: TextRunStyle::default(),
                        })],
                    })],
                },
            ],
        };

        let bytes = write_docx_bytes(&doc).expect("write multi-section docx");
        let parsed = parse_docx_bytes(&bytes).expect("parse multi-section docx");

        assert_eq!(parsed.sections.len(), 2);
        assert_eq!(
            parsed.sections[0].page_setup.orientation,
            PageOrientation::Portrait
        );
        assert_eq!(
            parsed.sections[1].page_setup.orientation,
            PageOrientation::Landscape
        );
        assert_eq!(parsed.sections[0].blocks.len(), 4);

        let BlockNode::List(list) = &parsed.sections[0].blocks[2] else {
            panic!("expected list block");
        };
        assert_eq!(list.number_format, Some(ListNumberFormat::Persian));
        assert_eq!(list.items[0].children[0].kind, ListKind::Bullet);

        let BlockNode::Table(tbl) = &parsed.sections[0].blocks[3] else {
            panic!("expected table block");
        };
        assert_eq!(tbl.rows[0].cells[0].row_span, 2);
        assert_eq!(tbl.rows[1].cells.len(), 1);
    }

    #[test]
    fn atomic_save_leaves_no_temp_files_on_success_or_failure() {
        let doc = KaghazDocument::default();
        let dir = TempDir::new().expect("tempdir");
        let target = dir.path().join("output.docx");

        write_docx_path(&doc, &target).expect("atomic save succeeds");
        assert!(target.exists());

        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(".kaghaz-tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "no temp files left on success");

        // Simulated commit failure must also clean up temp files
        let bytes = write_docx_bytes(&doc).expect("bytes");
        let fail_target = dir.path().join("fail.docx");
        let err = package::write_bytes_atomically(&bytes, &fail_target, |_tmp, _dst| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "simulated rename failure",
            ))
        })
        .unwrap_err();
        assert_eq!(err.code(), AppErrorCode::IoError);

        let leftovers_after_fail: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(".kaghaz-tmp-"))
            .collect();
        assert!(
            leftovers_after_fail.is_empty(),
            "no temp files left on failure"
        );
    }
}
