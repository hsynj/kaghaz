use kaghaz_lib::document_model::{
    BlockNode, BorderSpec, BorderStyle, CellPadding, DocumentMetadata, HeadingBlock,
    HyperlinkInline, InlineNode, KAGHAZ_SCHEMA_VERSION, KaghazDocument, LineSpacing, ListBlock,
    ListItem, ListKind, ListNumberFormat, PageOrientation, PageSetup, PageSizePreset,
    ParagraphBlock, ParagraphIndent, ParagraphSpacing, ParagraphStyle, ScriptPosition, Section,
    TableBlock, TableBorders, TableCell, TableProps, TableRow, TextAlignment, TextDirection,
    TextRun, TextRunStyle, UnderlineStyle, VerticalAlignment, validate_document,
};
use kaghaz_lib::docx_parser::parse_docx_bytes;
use kaghaz_lib::docx_writer::write_docx_bytes;
use pretty_assertions::assert_eq;
use std::time::Instant;

const SCHEMA_CONTRACT_SAMPLE_JSON: &str = r##"{
  "schemaVersion": 1,
  "metadata": {
    "title": "گزارش معماری کاغذ",
    "author": "Ho3yn",
    "language": "fa-IR"
  },
  "sections": [
    {
      "id": "sec-1",
      "pageSetup": {
        "preset": "a4",
        "orientation": "portrait",
        "widthTwips": 11906,
        "heightTwips": 16838,
        "margins": {
          "topTwips": 1440,
          "rightTwips": 1440,
          "bottomTwips": 1440,
          "leftTwips": 1440,
          "headerTwips": 720,
          "footerTwips": 720
        },
        "defaultDirection": "rtl"
      },
      "blocks": [
        {
          "type": "heading",
          "id": "blk-1",
          "level": 1,
          "style": {
            "direction": "rtl",
            "alignment": "start",
            "spacing": {
              "beforeTwips": 240,
              "afterTwips": 120,
              "line": { "mode": "multiple", "factor": 1.2 }
            },
            "indent": { "startTwips": 0, "endTwips": 0, "firstLineTwips": 0 }
          },
          "inlines": [
            {
              "type": "text",
              "text": "معرفی واژه‌پرداز Kaghaz",
              "style": {
                "bold": true,
                "fontFamily": "Inter",
                "csFontFamily": "Vazirmatn",
                "fontSizePt": 18,
                "color": "#0F172A"
              }
            }
          ]
        },
        {
          "type": "paragraph",
          "id": "blk-2",
          "style": {
            "direction": "rtl",
            "alignment": "justify",
            "spacing": {
              "beforeTwips": 0,
              "afterTwips": 160,
              "line": { "mode": "multiple", "factor": 1.5 }
            },
            "indent": { "startTwips": 0, "endTwips": 0, "firstLineTwips": 0 }
          },
          "inlines": [
            {
              "type": "text",
              "text": "پشتیبانی بومی از متن دوزبانه با موتور ",
              "style": { "csFontFamily": "Vazirmatn", "fontSizePt": 12 }
            },
            {
              "type": "text",
              "text": "Rust + Tauri v2",
              "style": {
                "bold": true,
                "fontFamily": "Inter",
                "fontSizePt": 12,
                "direction": "ltr"
              }
            },
            {
              "type": "text",
              "text": " و سازگاری کامل با استاندارد ",
              "style": { "csFontFamily": "Vazirmatn", "fontSizePt": 12 }
            },
            {
              "type": "hyperlink",
              "href": "https://ecma-international.org/publications-and-standards/standards/ecma-376/",
              "tooltip": "ECMA-376 Office Open XML",
              "runs": [
                {
                  "text": "OOXML",
                  "style": {
                    "underline": "single",
                    "color": "#2563EB",
                    "fontFamily": "Inter",
                    "fontSizePt": 12,
                    "direction": "ltr"
                  }
                }
              ]
            },
            {
              "type": "text",
              "text": ".",
              "style": { "csFontFamily": "Vazirmatn", "fontSizePt": 12 }
            }
          ]
        }
      ]
    }
  ]
}"##;

fn collect_paragraph_text(inlines: &[InlineNode]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            InlineNode::Text(r) => out.push_str(&r.text),
            InlineNode::Hyperlink(h) => {
                for r in &h.runs {
                    out.push_str(&r.text);
                }
            }
            InlineNode::Image(_) => {}
            InlineNode::HardBreak => out.push('\n'),
            InlineNode::Tab => out.push('\t'),
        }
    }
    out
}

#[test]
fn schema_contract_sample_json_roundtrips_through_docx() {
    let original: KaghazDocument =
        serde_json::from_str(SCHEMA_CONTRACT_SAMPLE_JSON).expect("schema contract JSON parses");
    validate_document(&original).expect("original document valid");

    let bytes = write_docx_bytes(&original).expect("write_docx_bytes");
    let reparsed = parse_docx_bytes(&bytes).expect("parse_docx_bytes");

    assert_eq!(reparsed.schema_version, 1);
    assert_eq!(reparsed.metadata, original.metadata);
    assert_eq!(reparsed.sections.len(), 1);
    assert_eq!(
        reparsed.sections[0].page_setup,
        original.sections[0].page_setup
    );
    assert_eq!(reparsed.sections[0].blocks.len(), 2);

    let BlockNode::Heading(h) = &reparsed.sections[0].blocks[0] else {
        panic!("expected heading block");
    };
    assert_eq!(h.level, 1);
    assert_eq!(h.style.direction, TextDirection::Rtl);
    assert_eq!(h.style.alignment, TextAlignment::Start);
    assert_eq!(h.style.spacing.before_twips, 240);
    assert_eq!(h.style.spacing.after_twips, 120);
    let InlineNode::Text(h_run) = &h.inlines[0] else {
        panic!("expected heading text run");
    };
    assert_eq!(h_run.text, "معرفی واژه‌پرداز Kaghaz");
    assert_eq!(h_run.style.bold, Some(true));
    assert_eq!(h_run.style.font_family.as_deref(), Some("Inter"));
    assert_eq!(h_run.style.cs_font_family.as_deref(), Some("Vazirmatn"));
    assert_eq!(h_run.style.font_size_pt, Some(18.0));
    assert_eq!(h_run.style.color.as_deref(), Some("#0F172A"));

    let BlockNode::Paragraph(p) = &reparsed.sections[0].blocks[1] else {
        panic!("expected paragraph block");
    };
    assert_eq!(p.style.direction, TextDirection::Rtl);
    assert_eq!(p.style.alignment, TextAlignment::Justify);
    assert_eq!(
        collect_paragraph_text(&p.inlines),
        "پشتیبانی بومی از متن دوزبانه با موتور Rust + Tauri v2 و سازگاری کامل با استاندارد OOXML."
    );
    let hyperlink = p
        .inlines
        .iter()
        .find_map(|i| match i {
            InlineNode::Hyperlink(h) => Some(h),
            _ => None,
        })
        .expect("hyperlink preserved");
    assert_eq!(
        hyperlink.href,
        "https://ecma-international.org/publications-and-standards/standards/ecma-376/"
    );
    assert_eq!(
        hyperlink.tooltip.as_deref(),
        Some("ECMA-376 Office Open XML")
    );
    assert_eq!(hyperlink.runs[0].text, "OOXML");
    assert_eq!(hyperlink.runs[0].style.color.as_deref(), Some("#2563EB"));
}

#[test]
fn bidi_zwnj_directional_marks_whitespace_hyperlinks_breaks_and_tabs_roundtrip() {
    let text_with_zwnj_and_marks =
        "  \u{200f}من به خانه می‌روم و واژه‌پرداز نیم‌فاصله‌ها را نگه می‌دارد\u{200e}  ";

    let doc = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata {
            title: Some("BiDi Torture Test".to_string()),
            language: Some("fa-IR".to_string()),
            ..DocumentMetadata::default()
        },
        sections: vec![Section {
            id: "sec-bidi".to_string(),
            page_setup: PageSetup::from_preset(
                PageSizePreset::A4,
                PageOrientation::Portrait,
                TextDirection::Rtl,
            ),
            blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                id: "p-torture".to_string(),
                style: ParagraphStyle {
                    direction: TextDirection::Rtl,
                    alignment: TextAlignment::Start,
                    spacing: ParagraphSpacing {
                        before_twips: 100,
                        after_twips: 200,
                        line: LineSpacing::Exact { twips: 360 },
                    },
                    indent: ParagraphIndent {
                        start_twips: 360,
                        end_twips: 180,
                        first_line_twips: 240,
                    },
                    ..ParagraphStyle::default()
                },
                inlines: vec![
                    InlineNode::Text(TextRun {
                        text: text_with_zwnj_and_marks.to_string(),
                        style: TextRunStyle {
                            font_family: Some("Inter".to_string()),
                            cs_font_family: Some("Vazirmatn".to_string()),
                            font_size_pt: Some(13.5),
                            direction: Some(TextDirection::Rtl),
                            ..TextRunStyle::default()
                        },
                    }),
                    InlineNode::Tab,
                    InlineNode::Text(TextRun {
                        text: "  repeated   spaces  ".to_string(),
                        style: TextRunStyle {
                            bold: Some(true),
                            italic: Some(true),
                            underline: Some(UnderlineStyle::Double),
                            strikethrough: Some(true),
                            script: Some(ScriptPosition::Superscript),
                            color: Some("#1E293B".to_string()),
                            background_color: Some("#FEF08A".to_string()),
                            font_family: Some("Inter".to_string()),
                            cs_font_family: Some("Vazirmatn".to_string()),
                            font_size_pt: Some(11.0),
                            direction: Some(TextDirection::Ltr),
                        },
                    }),
                    InlineNode::HardBreak,
                    InlineNode::Hyperlink(HyperlinkInline {
                        href: "https://kaghaz.dev/bidi?q=fa&v=1".to_string(),
                        tooltip: Some("BiDi Spec".to_string()),
                        runs: vec![TextRun {
                            text: "مستندات فنی".to_string(),
                            style: TextRunStyle {
                                underline: Some(UnderlineStyle::Single),
                                color: Some("#2563EB".to_string()),
                                cs_font_family: Some("Vazirmatn".to_string()),
                                direction: Some(TextDirection::Rtl),
                                ..TextRunStyle::default()
                            },
                        }],
                    }),
                ],
            })],
        }],
    };

    let bytes = write_docx_bytes(&doc).expect("write bidi torture doc");
    let parsed = parse_docx_bytes(&bytes).expect("parse bidi torture doc");

    let BlockNode::Paragraph(p) = &parsed.sections[0].blocks[0] else {
        panic!("expected paragraph");
    };
    assert_eq!(p.style.direction, TextDirection::Rtl);
    assert_eq!(p.style.spacing.before_twips, 100);
    assert_eq!(p.style.spacing.after_twips, 200);
    assert_eq!(p.style.spacing.line, LineSpacing::Exact { twips: 360 });
    assert_eq!(p.style.indent.start_twips, 360);
    assert_eq!(p.style.indent.end_twips, 180);
    assert_eq!(p.style.indent.first_line_twips, 240);

    let InlineNode::Text(r0) = &p.inlines[0] else {
        panic!("expected first text run");
    };
    assert_eq!(r0.text, text_with_zwnj_and_marks);
    assert!(r0.text.contains("می\u{200c}روم"));
    assert!(r0.text.contains("واژه\u{200c}پرداز"));
    assert!(r0.text.contains("نیم\u{200c}فاصله\u{200c}ها"));
    assert!(r0.text.contains('\u{200f}') && r0.text.contains('\u{200e}'));
    assert_eq!(r0.style.font_family.as_deref(), Some("Inter"));
    assert_eq!(r0.style.cs_font_family.as_deref(), Some("Vazirmatn"));
    assert_eq!(r0.style.font_size_pt, Some(13.5));

    assert_eq!(p.inlines[1], InlineNode::Tab);

    let InlineNode::Text(r2) = &p.inlines[2] else {
        panic!("expected second text run");
    };
    assert_eq!(r2.text, "  repeated   spaces  ");
    assert_eq!(r2.style.bold, Some(true));
    assert_eq!(r2.style.italic, Some(true));
    assert_eq!(r2.style.underline, Some(UnderlineStyle::Double));
    assert_eq!(r2.style.strikethrough, Some(true));
    assert_eq!(r2.style.script, Some(ScriptPosition::Superscript));
    assert_eq!(r2.style.color.as_deref(), Some("#1E293B"));
    assert_eq!(r2.style.background_color.as_deref(), Some("#FEF08A"));

    assert_eq!(p.inlines[3], InlineNode::HardBreak);

    let InlineNode::Hyperlink(link) = &p.inlines[4] else {
        panic!("expected hyperlink");
    };
    assert_eq!(link.href, "https://kaghaz.dev/bidi?q=fa&v=1");
    assert_eq!(link.tooltip.as_deref(), Some("BiDi Spec"));
    assert_eq!(link.runs[0].text, "مستندات فنی");
}

#[test]
fn nested_bullet_and_persian_lists_roundtrip_accurately() {
    let doc = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata::default(),
        sections: vec![Section {
            id: "sec-lists".to_string(),
            page_setup: PageSetup::from_preset(
                PageSizePreset::A4,
                PageOrientation::Portrait,
                TextDirection::Rtl,
            ),
            blocks: vec![
                BlockNode::List(ListBlock {
                    id: "l-bullet".to_string(),
                    list_id: "10".to_string(),
                    kind: ListKind::Bullet,
                    number_format: None,
                    start_index: None,
                    direction: TextDirection::Ltr,
                    items: vec![ListItem {
                        id: "b-1".to_string(),
                        paragraph_style: ParagraphStyle {
                            direction: TextDirection::Ltr,
                            ..ParagraphStyle::default()
                        },
                        inlines: vec![InlineNode::Text(TextRun {
                            text: "Root bullet".to_string(),
                            style: TextRunStyle::default(),
                        })],
                        children: vec![ListBlock {
                            id: "l-bullet-sub".to_string(),
                            list_id: "10".to_string(),
                            kind: ListKind::Bullet,
                            number_format: None,
                            start_index: None,
                            direction: TextDirection::Ltr,
                            items: vec![ListItem {
                                id: "b-1-1".to_string(),
                                paragraph_style: ParagraphStyle {
                                    direction: TextDirection::Ltr,
                                    ..ParagraphStyle::default()
                                },
                                inlines: vec![InlineNode::Text(TextRun {
                                    text: "Child bullet".to_string(),
                                    style: TextRunStyle::default(),
                                })],
                                children: vec![],
                            }],
                        }],
                    }],
                }),
                BlockNode::List(ListBlock {
                    id: "l-persian".to_string(),
                    list_id: "20".to_string(),
                    kind: ListKind::Ordered,
                    number_format: Some(ListNumberFormat::Persian),
                    start_index: Some(1),
                    direction: TextDirection::Rtl,
                    items: vec![
                        ListItem {
                            id: "fa-1".to_string(),
                            paragraph_style: ParagraphStyle {
                                direction: TextDirection::Rtl,
                                ..ParagraphStyle::default()
                            },
                            inlines: vec![InlineNode::Text(TextRun {
                                text: "بخش یکم".to_string(),
                                style: TextRunStyle {
                                    cs_font_family: Some("Vazirmatn".to_string()),
                                    direction: Some(TextDirection::Rtl),
                                    ..TextRunStyle::default()
                                },
                            })],
                            children: vec![ListBlock {
                                id: "l-persian-sub".to_string(),
                                list_id: "20".to_string(),
                                kind: ListKind::Ordered,
                                number_format: Some(ListNumberFormat::Persian),
                                start_index: Some(1),
                                direction: TextDirection::Rtl,
                                items: vec![ListItem {
                                    id: "fa-1-1".to_string(),
                                    paragraph_style: ParagraphStyle {
                                        direction: TextDirection::Rtl,
                                        ..ParagraphStyle::default()
                                    },
                                    inlines: vec![InlineNode::Text(TextRun {
                                        text: "زیربخش نخست".to_string(),
                                        style: TextRunStyle {
                                            cs_font_family: Some("Vazirmatn".to_string()),
                                            direction: Some(TextDirection::Rtl),
                                            ..TextRunStyle::default()
                                        },
                                    })],
                                    children: vec![],
                                }],
                            }],
                        },
                        ListItem {
                            id: "fa-2".to_string(),
                            paragraph_style: ParagraphStyle {
                                direction: TextDirection::Rtl,
                                ..ParagraphStyle::default()
                            },
                            inlines: vec![InlineNode::Text(TextRun {
                                text: "بخش دوم".to_string(),
                                style: TextRunStyle {
                                    cs_font_family: Some("Vazirmatn".to_string()),
                                    direction: Some(TextDirection::Rtl),
                                    ..TextRunStyle::default()
                                },
                            })],
                            children: vec![],
                        },
                    ],
                }),
            ],
        }],
    };

    let bytes = write_docx_bytes(&doc).expect("write nested lists");
    let parsed = parse_docx_bytes(&bytes).expect("parse nested lists");

    assert_eq!(parsed.sections[0].blocks.len(), 2);

    let BlockNode::List(bullets) = &parsed.sections[0].blocks[0] else {
        panic!("expected bullet list");
    };
    assert_eq!(bullets.kind, ListKind::Bullet);
    assert_eq!(bullets.items.len(), 1);
    assert_eq!(collect_paragraph_text(&bullets.items[0].inlines), "Root bullet");
    assert_eq!(bullets.items[0].children.len(), 1);
    assert_eq!(
        collect_paragraph_text(&bullets.items[0].children[0].items[0].inlines),
        "Child bullet"
    );

    let BlockNode::List(persian) = &parsed.sections[0].blocks[1] else {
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
    assert_eq!(
        collect_paragraph_text(&persian.items[0].children[0].items[0].inlines),
        "زیربخش نخست"
    );
    assert_eq!(collect_paragraph_text(&persian.items[1].inlines), "بخش دوم");
}

#[test]
fn rtl_and_ltr_tables_with_spans_borders_shading_and_padding_roundtrip() {
    let border = BorderSpec {
        style: BorderStyle::Single,
        size_eighth_pt: 6,
        color: "#64748B".to_string(),
    };
    let padding = CellPadding {
        top_twips: 80,
        right_twips: 120,
        bottom_twips: 80,
        left_twips: 120,
    };

    let rtl_table = TableBlock {
        id: "tbl-rtl".to_string(),
        props: TableProps {
            bidi_visual: true,
            alignment: TextAlignment::Center,
            column_widths_twips: vec![3000, 3000, 3000],
            borders: Some(TableBorders {
                top: Some(border.clone()),
                right: Some(border.clone()),
                bottom: Some(border.clone()),
                left: Some(border.clone()),
                inside_horizontal: Some(border.clone()),
                inside_vertical: Some(border),
            }),
        },
        rows: vec![
            TableRow {
                id: "r1".to_string(),
                is_header: true,
                height_twips: Some(500),
                cells: vec![
                    TableCell {
                        id: "c11".to_string(),
                        is_header: true,
                        col_span: 2,
                        row_span: 1,
                        width_twips: Some(6000),
                        vertical_align: Some(VerticalAlignment::Center),
                        background_color: Some("#F1F5F9".to_string()),
                        borders: None,
                        padding_twips: Some(padding),
                        blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                            id: "cp11".to_string(),
                            style: ParagraphStyle {
                                direction: TextDirection::Rtl,
                                ..ParagraphStyle::default()
                            },
                            inlines: vec![InlineNode::Text(TextRun {
                                text: "سرستون ادغام‌شده".to_string(),
                                style: TextRunStyle::default(),
                            })],
                        })],
                    },
                    TableCell {
                        id: "c12".to_string(),
                        is_header: true,
                        col_span: 1,
                        row_span: 2,
                        width_twips: Some(3000),
                        vertical_align: Some(VerticalAlignment::Top),
                        background_color: Some("#E2E8F0".to_string()),
                        borders: None,
                        padding_twips: None,
                        blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                            id: "cp12".to_string(),
                            style: ParagraphStyle {
                                direction: TextDirection::Rtl,
                                ..ParagraphStyle::default()
                            },
                            inlines: vec![InlineNode::Text(TextRun {
                                text: "ستون عمودی".to_string(),
                                style: TextRunStyle::default(),
                            })],
                        })],
                    },
                ],
            },
            TableRow {
                id: "r2".to_string(),
                is_header: false,
                height_twips: None,
                cells: vec![
                    TableCell {
                        id: "c21".to_string(),
                        is_header: false,
                        col_span: 1,
                        row_span: 1,
                        width_twips: Some(3000),
                        vertical_align: None,
                        background_color: None,
                        borders: None,
                        padding_twips: None,
                        blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                            id: "cp21".to_string(),
                            style: ParagraphStyle::default(),
                            inlines: vec![InlineNode::Text(TextRun {
                                text: "داده ۱".to_string(),
                                style: TextRunStyle::default(),
                            })],
                        })],
                    },
                    TableCell {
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
                            inlines: vec![InlineNode::Text(TextRun {
                                text: "داده ۲".to_string(),
                                style: TextRunStyle::default(),
                            })],
                        })],
                    },
                ],
            },
        ],
    };

    let ltr_table = TableBlock {
        id: "tbl-ltr".to_string(),
        props: TableProps {
            bidi_visual: false,
            alignment: TextAlignment::Start,
            column_widths_twips: vec![4500, 4500],
            borders: None,
        },
        rows: vec![TableRow {
            id: "lr1".to_string(),
            is_header: false,
            height_twips: None,
            cells: vec![
                TableCell {
                    id: "lc1".to_string(),
                    is_header: false,
                    col_span: 1,
                    row_span: 1,
                    width_twips: Some(4500),
                    vertical_align: None,
                    background_color: None,
                    borders: None,
                    padding_twips: None,
                    blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                        id: "lcp1".to_string(),
                        style: ParagraphStyle {
                            direction: TextDirection::Ltr,
                            ..ParagraphStyle::default()
                        },
                        inlines: vec![InlineNode::Text(TextRun {
                            text: "LTR Cell A".to_string(),
                            style: TextRunStyle::default(),
                        })],
                    })],
                },
                TableCell {
                    id: "lc2".to_string(),
                    is_header: false,
                    col_span: 1,
                    row_span: 1,
                    width_twips: Some(4500),
                    vertical_align: None,
                    background_color: None,
                    borders: None,
                    padding_twips: None,
                    blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                        id: "lcp2".to_string(),
                        style: ParagraphStyle {
                            direction: TextDirection::Ltr,
                            ..ParagraphStyle::default()
                        },
                        inlines: vec![InlineNode::Text(TextRun {
                            text: "LTR Cell B".to_string(),
                            style: TextRunStyle::default(),
                        })],
                    })],
                },
            ],
        }],
    };

    let doc = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata::default(),
        sections: vec![Section {
            id: "sec-tbl".to_string(),
            page_setup: PageSetup::from_preset(
                PageSizePreset::A4,
                PageOrientation::Portrait,
                TextDirection::Rtl,
            ),
            blocks: vec![BlockNode::Table(rtl_table), BlockNode::Table(ltr_table)],
        }],
    };

    let bytes = write_docx_bytes(&doc).expect("write tables doc");
    let parsed = parse_docx_bytes(&bytes).expect("parse tables doc");

    let BlockNode::Table(p_rtl) = &parsed.sections[0].blocks[0] else {
        panic!("expected RTL table");
    };
    assert!(p_rtl.props.bidi_visual);
    assert_eq!(p_rtl.props.alignment, TextAlignment::Center);
    assert_eq!(p_rtl.props.column_widths_twips, vec![3000, 3000, 3000]);
    assert!(p_rtl.props.borders.is_some());
    assert!(p_rtl.rows[0].is_header);
    assert_eq!(p_rtl.rows[0].cells[0].col_span, 2);
    assert_eq!(
        p_rtl.rows[0].cells[0].background_color.as_deref(),
        Some("#F1F5F9")
    );
    assert_eq!(p_rtl.rows[0].cells[0].padding_twips, Some(padding));
    assert_eq!(p_rtl.rows[0].cells[1].row_span, 2);
    assert_eq!(p_rtl.rows[1].cells.len(), 2);

    let BlockNode::Table(p_ltr) = &parsed.sections[0].blocks[1] else {
        panic!("expected LTR table");
    };
    assert!(!p_ltr.props.bidi_visual);
    assert_eq!(p_ltr.rows[0].cells.len(), 2);
}

#[test]
fn multi_section_portrait_rtl_and_landscape_ltr_roundtrips() {
    let doc = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata::default(),
        sections: vec![
            Section {
                id: "sec-1".to_string(),
                page_setup: PageSetup::from_preset(
                    PageSizePreset::A4,
                    PageOrientation::Portrait,
                    TextDirection::Rtl,
                ),
                blocks: vec![BlockNode::Heading(HeadingBlock {
                    id: "h-s1".to_string(),
                    level: 1,
                    style: ParagraphStyle {
                        direction: TextDirection::Rtl,
                        ..ParagraphStyle::default()
                    },
                    inlines: vec![InlineNode::Text(TextRun {
                        text: "بخش اول عمودی".to_string(),
                        style: TextRunStyle::default(),
                    })],
                })],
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
                        text: "Section two A4 landscape LTR".to_string(),
                        style: TextRunStyle::default(),
                    })],
                })],
            },
        ],
    };

    let bytes = write_docx_bytes(&doc).expect("write multi-section");
    let parsed = parse_docx_bytes(&bytes).expect("parse multi-section");

    assert_eq!(parsed.sections.len(), 2);
    assert_eq!(
        parsed.sections[0].page_setup.orientation,
        PageOrientation::Portrait
    );
    assert_eq!(
        parsed.sections[0].page_setup.default_direction,
        TextDirection::Rtl
    );
    assert_eq!(parsed.sections[0].page_setup.width_twips, 11906);
    assert_eq!(parsed.sections[0].page_setup.height_twips, 16838);

    assert_eq!(
        parsed.sections[1].page_setup.orientation,
        PageOrientation::Landscape
    );
    assert_eq!(
        parsed.sections[1].page_setup.default_direction,
        TextDirection::Ltr
    );
    assert_eq!(parsed.sections[1].page_setup.width_twips, 16838);
    assert_eq!(parsed.sections[1].page_setup.height_twips, 11906);
}

#[test]
fn fifty_page_25k_word_mixed_bidi_performance_benchmark() {
    // ~500 paragraphs * ~50 words = ~25,000 words across ~50 pages
    let persian_50_words = "واژه‌پرداز کاغذ یک نرم‌افزار مدرن دسکتاپ برای ویرایش متن‌های دوزبانه فارسی و انگلیسی است که با فناوری Rust و Tauri ساخته شده و ساختار استاندارد اسناد OOXML را به همراه نیم‌فاصله‌ها، جدول‌های راست‌به‌چپ، فهرست‌های شماره‌گذاری‌شده فارسی و قالب‌بندی دقیق صفحه‌بندی A4 بدون افت کیفیت حفظ و پردازش می‌کند تا تجربه‌ای سریع و پایدار ارائه دهد. ";
    let english_50_words = "Kaghaz is a modern bilingual desktop word processor built on Rust and Tauri v2 that guarantees faithful ECMA-376 OOXML round-tripping with crisp A4 and Letter sheet pagination, bidirectional UAX #9 paragraph resolution, complex-script font attributes, merged tables, and zero-width non-joiner fidelity across very large multi-page documents in production workloads. ";

    let mut blocks = Vec::with_capacity(500);
    for idx in 0..500usize {
        let is_rtl = idx % 2 == 0;
        let text = if is_rtl {
            format!("بند شماره {idx}: {persian_50_words}")
        } else {
            format!("Paragraph #{idx}: {english_50_words}")
        };
        blocks.push(BlockNode::Paragraph(ParagraphBlock {
            id: format!("bench-{idx}"),
            style: ParagraphStyle {
                direction: if is_rtl {
                    TextDirection::Rtl
                } else {
                    TextDirection::Ltr
                },
                alignment: TextAlignment::Start,
                ..ParagraphStyle::default()
            },
            inlines: vec![InlineNode::Text(TextRun {
                text,
                style: TextRunStyle {
                    font_family: Some("Inter".to_string()),
                    cs_font_family: Some("Vazirmatn".to_string()),
                    font_size_pt: Some(12.0),
                    direction: Some(if is_rtl {
                        TextDirection::Rtl
                    } else {
                        TextDirection::Ltr
                    }),
                    ..TextRunStyle::default()
                },
            })],
        }));
    }

    let doc = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata {
            title: Some("50-Page Mixed BiDi Benchmark".to_string()),
            ..DocumentMetadata::default()
        },
        sections: vec![Section {
            id: "sec-bench".to_string(),
            page_setup: PageSetup::from_preset(
                PageSizePreset::A4,
                PageOrientation::Portrait,
                TextDirection::Rtl,
            ),
            blocks,
        }],
    };

    let write_start = Instant::now();
    let bytes = write_docx_bytes(&doc).expect("write 50-page benchmark doc");
    let write_elapsed = write_start.elapsed();

    let parse_start = Instant::now();
    let parsed = parse_docx_bytes(&bytes).expect("parse 50-page benchmark doc");
    let parse_elapsed = parse_start.elapsed();

    println!(
        "[Kaghaz 50-page ~25k-word benchmark] bytes={} write_ms={:.2} parse_ms={:.2}",
        bytes.len(),
        write_elapsed.as_secs_f64() * 1000.0,
        parse_elapsed.as_secs_f64() * 1000.0
    );

    assert_eq!(parsed.sections[0].blocks.len(), 500);
    assert!(
        write_elapsed.as_millis() < 150,
        "write_docx_bytes exceeded 150ms budget: {:?}",
        write_elapsed
    );
    assert!(
        parse_elapsed.as_millis() < 150,
        "parse_docx_bytes exceeded 150ms budget: {:?}",
        parse_elapsed
    );
}

#[test]
fn embedded_png_image_roundtrips_through_docx_bytes() {
    use kaghaz_lib::document_model::ImageInline;
    use std::io::{Cursor, Read};
    use zip::ZipArchive;

    const PNG_1X1_DATA_URI: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

    let original_image = ImageInline {
        data_uri: PNG_1X1_DATA_URI.to_string(),
        mime_type: "image/png".to_string(),
        width_twips: Some(2400),
        height_twips: Some(1800),
        alt: Some("Kaghaz Sample Diagram".to_string()),
    };

    let doc = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata {
            title: Some("Embedded Image Roundtrip".to_string()),
            ..DocumentMetadata::default()
        },
        sections: vec![Section {
            id: "sec-img".to_string(),
            page_setup: PageSetup::default(),
            blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                id: "p-img".to_string(),
                style: ParagraphStyle::default(),
                inlines: vec![
                    InlineNode::Text(TextRun {
                        text: "تصویر نمونه: ".to_string(),
                        style: TextRunStyle {
                            cs_font_family: Some("Vazirmatn".to_string()),
                            ..TextRunStyle::default()
                        },
                    }),
                    InlineNode::Image(original_image.clone()),
                ],
            })],
        }],
    };

    let bytes = write_docx_bytes(&doc).expect("write embedded image docx");

    // Verify OOXML media entry, rels, content types, and drawing XML directly
    let mut archive = ZipArchive::new(Cursor::new(&bytes)).expect("valid docx ZIP");
    assert!(archive.by_name("word/media/image1.png").is_ok());

    let mut content_types = String::new();
    archive
        .by_name("[Content_Types].xml")
        .expect("content types")
        .read_to_string(&mut content_types)
        .expect("read content types");
    assert!(content_types.contains(r#"Extension="png""#));
    assert!(content_types.contains(r#"ContentType="image/png""#));

    let mut doc_rels = String::new();
    archive
        .by_name("word/_rels/document.xml.rels")
        .expect("doc rels")
        .read_to_string(&mut doc_rels)
        .expect("read doc rels");
    assert!(doc_rels.contains("relationships/image"));
    assert!(doc_rels.contains(r#"Target="media/image1.png""#));

    let mut doc_xml = String::new();
    archive
        .by_name("word/document.xml")
        .expect("document.xml")
        .read_to_string(&mut doc_xml)
        .expect("read document.xml");
    assert!(doc_xml.contains("<w:drawing>"));
    assert!(doc_xml.contains("<wp:inline"));
    assert!(doc_xml.contains(r#"cx="1524000""#)); // 2400 * 635
    assert!(doc_xml.contains(r#"cy="1143000""#)); // 1800 * 635
    assert!(doc_xml.contains(r#"descr="Kaghaz Sample Diagram""#));
    assert!(doc_xml.contains("<a:blip"));

    // Parse back into Canonical AST and verify lossless ImageInline equality
    let parsed = parse_docx_bytes(&bytes).expect("parse embedded image docx");
    let BlockNode::Paragraph(p) = &parsed.sections[0].blocks[0] else {
        panic!("expected paragraph");
    };
    assert_eq!(p.inlines.len(), 2);
    let InlineNode::Image(roundtripped_img) = &p.inlines[1] else {
        panic!("expected ImageInline");
    };
    assert_eq!(roundtripped_img, &original_image);
}

#[test]
fn roundtrips_headers_footers_and_persian_page_numbers_in_docx() {
    use kaghaz_lib::document_model::PageNumberFormat;
    use std::io::{Cursor, Read};
    use zip::ZipArchive;

    let mut page_setup = PageSetup::from_preset(
        PageSizePreset::A4,
        PageOrientation::Portrait,
        TextDirection::Rtl,
    );
    page_setup.header_text = Some("گزارش معماری کاغذ — محرمانه".to_string());
    page_setup.footer_text = Some("شرکت کاغذ".to_string());
    page_setup.show_page_numbers = Some(true);
    page_setup.page_number_format = Some(PageNumberFormat::Persian);

    let doc = KaghazDocument {
        schema_version: KAGHAZ_SCHEMA_VERSION,
        metadata: DocumentMetadata {
            title: Some("Header Footer Roundtrip".to_string()),
            ..DocumentMetadata::default()
        },
        sections: vec![Section {
            id: "sec-hf".to_string(),
            page_setup,
            blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                id: "p-hf-1".to_string(),
                style: ParagraphStyle {
                    direction: TextDirection::Rtl,
                    ..ParagraphStyle::default()
                },
                inlines: vec![InlineNode::Text(TextRun {
                    text: "متن نمونه صفحه اول".to_string(),
                    style: TextRunStyle {
                        cs_font_family: Some("Vazirmatn".to_string()),
                        direction: Some(TextDirection::Rtl),
                        ..TextRunStyle::default()
                    },
                })],
            })],
        }],
    };

    let bytes = write_docx_bytes(&doc).expect("write header/footer docx");

    let mut archive = ZipArchive::new(Cursor::new(&bytes)).expect("valid docx ZIP");
    assert!(archive.by_name("word/header1.xml").is_ok());
    assert!(archive.by_name("word/footer1.xml").is_ok());

    let mut content_types = String::new();
    archive
        .by_name("[Content_Types].xml")
        .expect("content types")
        .read_to_string(&mut content_types)
        .expect("read content types");
    assert!(content_types.contains(r#"PartName="/word/header1.xml""#));
    assert!(content_types.contains(r#"PartName="/word/footer1.xml""#));

    let mut doc_rels = String::new();
    archive
        .by_name("word/_rels/document.xml.rels")
        .expect("doc rels")
        .read_to_string(&mut doc_rels)
        .expect("read doc rels");
    assert!(doc_rels.contains("relationships/header"));
    assert!(doc_rels.contains("relationships/footer"));

    let mut footer_xml = String::new();
    archive
        .by_name("word/footer1.xml")
        .expect("footer1.xml")
        .read_to_string(&mut footer_xml)
        .expect("read footer1.xml");
    assert!(footer_xml.contains(r#"w:instr="PAGE""#));

    let mut doc_xml = String::new();
    archive
        .by_name("word/document.xml")
        .expect("document.xml")
        .read_to_string(&mut doc_xml)
        .expect("read document.xml");
    assert!(doc_xml.contains("<w:headerReference"));
    assert!(doc_xml.contains("<w:footerReference"));
    assert!(doc_xml.contains(r#"<w:pgNumType w:fmt="hindiNumbers""#));

    let parsed = parse_docx_bytes(&bytes).expect("parse header/footer docx");
    let parsed_setup = &parsed.sections[0].page_setup;
    assert_eq!(
        parsed_setup.header_text.as_deref(),
        Some("گزارش معماری کاغذ — محرمانه")
    );
    assert_eq!(parsed_setup.footer_text.as_deref(), Some("شرکت کاغذ"));
    assert_eq!(parsed_setup.show_page_numbers, Some(true));
    assert_eq!(
        parsed_setup.page_number_format,
        Some(PageNumberFormat::Persian)
    );
}
