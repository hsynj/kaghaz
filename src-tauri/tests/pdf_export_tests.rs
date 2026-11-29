use kaghaz_lib::commands::SessionState;
use kaghaz_lib::document_model::{
    BlockNode, BorderSpec, BorderStyle, HeadingBlock, HyperlinkInline, ImageInline, InlineNode,
    KaghazDocument, LineSpacing, ListBlock, ListItem, ListKind, ListNumberFormat,
    PageNumberFormat, PageOrientation, PageSetup, PageSizePreset, ParagraphBlock,
    ParagraphIndent, ParagraphSpacing, ParagraphStyle, Section, TableBlock, TableBorders,
    TableCell, TableProps, TableRow, TextAlignment, TextDirection, TextRun, TextRunStyle,
    UnderlineStyle, VerticalAlignment,
};
use kaghaz_lib::error::AppErrorCode;
use kaghaz_lib::pdf_export::{compile_document_to_pdf_bytes, export_document_to_pdf_path};
use tempfile::TempDir;

const PNG_1X1_DATA_URI: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

const PNG_1X1_BYTES: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0xFC, 0xCF, 0xC0, 0x50,
    0x0F, 0x00, 0x04, 0x85, 0x01, 0x80, 0x84, 0xA9, 0x8C, 0x21, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
fn exports_bilingual_rtl_ltr_document_with_table_and_images_to_valid_pdf() {
    let state = SessionState::default();
    state.replace_media(
        [(
            "media-logo-1".to_string(),
            ("image/png".to_string(), PNG_1X1_BYTES.to_vec()),
        )]
        .into(),
    );

    let mut page_setup =
        PageSetup::from_preset(PageSizePreset::A4, PageOrientation::Portrait, TextDirection::Rtl);
    page_setup.header_text = Some("سند آزمایشی کاغذ — Kaghaz PDF".to_string());
    page_setup.footer_text = Some("گزارش دوزبانه".to_string());
    page_setup.show_page_numbers = Some(true);
    page_setup.page_number_format = Some(PageNumberFormat::Persian);

    let doc = KaghazDocument {
        schema_version: 1,
        metadata: kaghaz_lib::document_model::DocumentMetadata {
            title: Some("گزارش دوزبانه کاغذ".to_string()),
            author: Some("Kaghaz Test".to_string()),
            language: Some("fa-IR".to_string()),
            ..Default::default()
        },
        sections: vec![Section {
            id: "sec-1".to_string(),
            page_setup,
            blocks: vec![
                BlockNode::Heading(HeadingBlock {
                    id: "h-1".to_string(),
                    level: 1,
                    style: ParagraphStyle {
                        direction: TextDirection::Rtl,
                        alignment: TextAlignment::Start,
                        spacing: ParagraphSpacing {
                            before_twips: 120,
                            after_twips: 120,
                            line: LineSpacing::Multiple { factor: 1.25 },
                        },
                        indent: ParagraphIndent::default(),
                        ..Default::default()
                    },
                    inlines: vec![InlineNode::Text(TextRun {
                        text: "عنوان گزارش دوزبانه".to_string(),
                        style: TextRunStyle {
                            bold: Some(true),
                            font_size_pt: Some(18.0),
                            color: Some("#0F172A".to_string()),
                            cs_font_family: Some("Vazirmatn".to_string()),
                            ..Default::default()
                        },
                    })],
                }),
                BlockNode::Paragraph(ParagraphBlock {
                    id: "p-bilingual".to_string(),
                    style: ParagraphStyle {
                        direction: TextDirection::Auto,
                        alignment: TextAlignment::Justify,
                        ..Default::default()
                    },
                    inlines: vec![
                        InlineNode::Text(TextRun {
                            text: "من به خانه می‌روم و از ".to_string(),
                            style: TextRunStyle {
                                cs_font_family: Some("Vazirmatn".to_string()),
                                font_size_pt: Some(12.0),
                                ..Default::default()
                            },
                        }),
                        InlineNode::Text(TextRun {
                            text: "Typst 0.15 + Rust".to_string(),
                            style: TextRunStyle {
                                bold: Some(true),
                                italic: Some(true),
                                underline: Some(UnderlineStyle::Single),
                                background_color: Some("#FEF08A".to_string()),
                                font_family: Some("Inter".to_string()),
                                direction: Some(TextDirection::Ltr),
                                ..Default::default()
                            },
                        }),
                        InlineNode::Text(TextRun {
                            text: " استفاده می‌کنم: ".to_string(),
                            style: TextRunStyle::default(),
                        }),
                        InlineNode::Hyperlink(HyperlinkInline {
                            href: "https://typst.app".to_string(),
                            tooltip: None,
                            runs: vec![TextRun {
                                text: "https://typst.app".to_string(),
                                style: TextRunStyle {
                                    color: Some("#2563EB".to_string()),
                                    direction: Some(TextDirection::Ltr),
                                    ..Default::default()
                                },
                            }],
                        }),
                        InlineNode::Tab,
                        InlineNode::Image(ImageInline {
                            data_uri: PNG_1X1_DATA_URI.to_string(),
                            mime_type: "image/png".to_string(),
                            width_twips: Some(720),
                            height_twips: Some(720),
                            alt: Some("Inline base64 pixel".to_string()),
                        }),
                        InlineNode::HardBreak,
                        InlineNode::Image(ImageInline {
                            data_uri: "kaghaz-media://localhost/media-logo-1".to_string(),
                            mime_type: "image/png".to_string(),
                            width_twips: Some(720),
                            height_twips: Some(720),
                            alt: Some("Session media store pixel".to_string()),
                        }),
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
                            ..Default::default()
                        },
                        inlines: vec![InlineNode::Text(TextRun {
                            text: "بند اول لیست فارسی".to_string(),
                            style: TextRunStyle::default(),
                        })],
                        children: vec![],
                    }],
                }),
                BlockNode::Table(TableBlock {
                    id: "tbl-bilingual".to_string(),
                    props: TableProps {
                        bidi_visual: true,
                        alignment: TextAlignment::Start,
                        column_widths_twips: vec![4500, 4500],
                        borders: Some(TableBorders {
                            top: Some(BorderSpec {
                                style: BorderStyle::Single,
                                size_eighth_pt: 6,
                                color: "#334155".to_string(),
                            }),
                            inside_horizontal: Some(BorderSpec {
                                style: BorderStyle::Single,
                                size_eighth_pt: 4,
                                color: "#CBD5E1".to_string(),
                            }),
                            inside_vertical: Some(BorderSpec {
                                style: BorderStyle::Single,
                                size_eighth_pt: 4,
                                color: "#CBD5E1".to_string(),
                            }),
                            ..Default::default()
                        }),
                    },
                    rows: vec![
                        TableRow {
                            id: "r-head".to_string(),
                            is_header: true,
                            height_twips: None,
                            cells: vec![
                                TableCell {
                                    id: "c-h1".to_string(),
                                    is_header: true,
                                    col_span: 1,
                                    row_span: 1,
                                    width_twips: Some(4500),
                                    vertical_align: Some(VerticalAlignment::Center),
                                    background_color: Some("#E2E8F0".to_string()),
                                    borders: None,
                                    padding_twips: None,
                                    blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                        id: "p-h1".to_string(),
                                        style: ParagraphStyle::default(),
                                        inlines: vec![InlineNode::Text(TextRun {
                                            text: "ستون فارسی".to_string(),
                                            style: TextRunStyle {
                                                bold: Some(true),
                                                ..Default::default()
                                            },
                                        })],
                                    })],
                                },
                                TableCell {
                                    id: "c-h2".to_string(),
                                    is_header: true,
                                    col_span: 1,
                                    row_span: 1,
                                    width_twips: Some(4500),
                                    vertical_align: Some(VerticalAlignment::Center),
                                    background_color: Some("#E2E8F0".to_string()),
                                    borders: None,
                                    padding_twips: None,
                                    blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                        id: "p-h2".to_string(),
                                        style: ParagraphStyle {
                                            direction: TextDirection::Ltr,
                                            ..Default::default()
                                        },
                                        inlines: vec![InlineNode::Text(TextRun {
                                            text: "English Column".to_string(),
                                            style: TextRunStyle {
                                                bold: Some(true),
                                                ..Default::default()
                                            },
                                        })],
                                    })],
                                },
                            ],
                        },
                        TableRow {
                            id: "r-body".to_string(),
                            is_header: false,
                            height_twips: None,
                            cells: vec![
                                TableCell {
                                    id: "c-b1".to_string(),
                                    is_header: false,
                                    col_span: 1,
                                    row_span: 1,
                                    width_twips: Some(4500),
                                    vertical_align: None,
                                    background_color: None,
                                    borders: None,
                                    padding_twips: None,
                                    blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                        id: "p-b1".to_string(),
                                        style: ParagraphStyle::default(),
                                        inlines: vec![InlineNode::Text(TextRun {
                                            text: "مقدار راست‌به‌چپ".to_string(),
                                            style: TextRunStyle::default(),
                                        })],
                                    })],
                                },
                                TableCell {
                                    id: "c-b2".to_string(),
                                    is_header: false,
                                    col_span: 1,
                                    row_span: 1,
                                    width_twips: Some(4500),
                                    vertical_align: None,
                                    background_color: None,
                                    borders: None,
                                    padding_twips: None,
                                    blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                        id: "p-b2".to_string(),
                                        style: ParagraphStyle {
                                            direction: TextDirection::Ltr,
                                            ..Default::default()
                                        },
                                        inlines: vec![InlineNode::Text(TextRun {
                                            text: "LTR Value $100 #1".to_string(),
                                            style: TextRunStyle::default(),
                                        })],
                                    })],
                                },
                            ],
                        },
                    ],
                }),
            ],
        }],
    };

    let temp_dir = TempDir::new().expect("tempdir");
    let out_path = temp_dir.path().join("bilingual-export");

    let written_path = export_document_to_pdf_path(
        &doc,
        &out_path,
        Some(&|media_id| state.get_media(media_id)),
    )
    .expect("bilingual PDF export should succeed");

    assert_eq!(
        written_path.extension().and_then(|e| e.to_str()),
        Some("pdf")
    );
    assert!(written_path.exists(), "PDF file must exist on disk");

    let bytes = std::fs::read(&written_path).expect("read exported PDF");
    assert!(
        bytes.len() > 1024,
        "expected non-trivial PDF size, got {} bytes",
        bytes.len()
    );
    assert!(bytes.starts_with(b"%PDF-"), "PDF must start with %PDF-");

    let tail_start = bytes.len().saturating_sub(64);
    let tail_str = String::from_utf8_lossy(&bytes[tail_start..]);
    assert!(
        tail_str.contains("%%EOF"),
        "PDF must end with %%EOF marker, tail was: {tail_str:?}"
    );

    let leftovers: Vec<_> = std::fs::read_dir(temp_dir.path())
        .expect("read_dir")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(".kaghaz-tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "atomic PDF export must leave zero temp files"
    );
}

#[test]
fn missing_kaghaz_media_id_returns_validation_error() {
    let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Ltr);
    doc.sections[0].blocks = vec![BlockNode::Paragraph(ParagraphBlock {
        id: "p-missing-media".to_string(),
        style: ParagraphStyle::default(),
        inlines: vec![InlineNode::Image(ImageInline {
            data_uri: "kaghaz-media://localhost/missing-asset-99".to_string(),
            mime_type: "image/png".to_string(),
            width_twips: Some(720),
            height_twips: Some(720),
            alt: None,
        })],
    })];

    let state = SessionState::default();
    let err = compile_document_to_pdf_bytes(&doc, Some(&|media_id| state.get_media(media_id)))
        .expect_err("missing media asset must fail cleanly");
    assert_eq!(err.code(), AppErrorCode::ValidationError);
}

