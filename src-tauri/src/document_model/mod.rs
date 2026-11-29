//! Canonical Document AST (`KaghazDocument`) and validation logic.

pub mod block;
pub mod document;
pub mod inline;
pub mod section;
pub mod table;
pub mod units;
pub mod validate;

pub use block::{
    BlockNode, HeadingBlock, LineSpacing, ListBlock, ListItem, ListKind, ListNumberFormat,
    ParagraphBlock, ParagraphIndent, ParagraphSpacing, ParagraphStyle,
};
pub use document::{
    DOCX_LOAD_PROGRESS_EVENT, DocumentMetadata, DocumentSession, KAGHAZ_SCHEMA_VERSION,
    KaghazDocument, LoadProgressPayload, LoadProgressStage, SaveDocumentRequest,
    SaveDocumentResponse,
};
pub type Document = KaghazDocument;
pub use inline::{
    HexColor, HyperlinkInline, ImageInline, InlineNode, ScriptPosition, TextAlignment,
    TextDirection, TextRun, TextRunStyle, UnderlineStyle,
};
pub use section::{
    PageMargins, PageNumberFormat, PageOrientation, PageSetup, PageSizePreset, Section,
};
pub use table::{
    BorderSpec, BorderStyle, CellBorders, CellPadding, TableBlock, TableBorders, TableCell,
    TableProps, TableRow, VerticalAlignment,
};
pub use units::{
    A4_HEIGHT_TWIPS, A4_WIDTH_TWIPS, LEGAL_HEIGHT_TWIPS, LEGAL_WIDTH_TWIPS, LETTER_HEIGHT_TWIPS,
    LETTER_WIDTH_TWIPS, TWIPS_PER_CSS_PX, TWIPS_PER_INCH, TWIPS_PER_PT, half_points_to_pt,
    pt_to_half_points, pt_to_twips, px_to_twips, twips_to_pt, twips_to_px,
};
pub use validate::{
    KAGHAZ_MEDIA_SCHEME, extract_kaghaz_media_id, is_valid_hex_color, is_valid_image_uri,
    validate_document,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppErrorCode;
    use pretty_assertions::assert_eq;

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

    fn assert_json_equiv(actual: &serde_json::Value, expected: &serde_json::Value, path: &str) {
        use serde_json::Value;
        match (actual, expected) {
            (Value::Object(a), Value::Object(e)) => {
                let a_keys: Vec<&String> = a.keys().collect();
                let e_keys: Vec<&String> = e.keys().collect();
                assert_eq!(a_keys, e_keys, "object keys mismatch at {path}");
                for (k, ev) in e {
                    let av = a.get(k).expect("key checked above");
                    assert_json_equiv(av, ev, &format!("{path}.{k}"));
                }
            }
            (Value::Array(a), Value::Array(e)) => {
                assert_eq!(a.len(), e.len(), "array length mismatch at {path}");
                for (idx, (av, ev)) in a.iter().zip(e.iter()).enumerate() {
                    assert_json_equiv(av, ev, &format!("{path}[{idx}]"));
                }
            }
            (Value::Number(a), Value::Number(e)) => {
                let af = a.as_f64().expect("finite JSON number");
                let ef = e.as_f64().expect("finite JSON number");
                assert!(
                    (af - ef).abs() <= 1e-6,
                    "number mismatch at {path}: actual {af} vs expected {ef}"
                );
            }
            _ => assert_eq!(actual, expected, "value mismatch at {path}"),
        }
    }

    #[test]
    fn schema_contract_section_4_json_snapshot_roundtrip() {
        let expected_value: serde_json::Value =
            serde_json::from_str(SCHEMA_CONTRACT_SAMPLE_JSON).expect("sample JSON is valid");

        let doc: KaghazDocument = serde_json::from_str(SCHEMA_CONTRACT_SAMPLE_JSON)
            .expect("sample JSON deserializes into KaghazDocument");
        validate_document(&doc).expect("sample document passes validation");

        let reserialized =
            serde_json::to_value(&doc).expect("KaghazDocument serializes back to JSON value");

        assert_json_equiv(&reserialized, &expected_value, "$");

        let json_str = serde_json::to_string(&doc).expect("serializes to string");
        let reparsed: KaghazDocument =
            serde_json::from_str(&json_str).expect("reparses back into KaghazDocument");
        assert_eq!(reparsed, doc);
    }

    #[test]
    fn new_blank_creates_valid_document_for_presets() {
        let a4_rtl = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Rtl);
        assert_eq!(a4_rtl.schema_version, 1);
        assert_eq!(a4_rtl.sections.len(), 1);
        assert_eq!(a4_rtl.sections[0].page_setup.width_twips, A4_WIDTH_TWIPS);
        assert_eq!(a4_rtl.sections[0].page_setup.height_twips, A4_HEIGHT_TWIPS);
        assert_eq!(
            a4_rtl.sections[0].page_setup.default_direction,
            TextDirection::Rtl
        );
        validate_document(&a4_rtl).expect("blank A4 RTL document is valid");

        let letter_ltr = KaghazDocument::new_blank(PageSizePreset::Letter, TextDirection::Ltr);
        assert_eq!(
            letter_ltr.sections[0].page_setup.width_twips,
            LETTER_WIDTH_TWIPS
        );
        assert_eq!(
            letter_ltr.sections[0].page_setup.height_twips,
            LETTER_HEIGHT_TWIPS
        );
        validate_document(&letter_ltr).expect("blank Letter LTR document is valid");
    }

    #[test]
    fn validates_schema_version_sections_margins_headings_colors_and_cells() {
        // Unsupported schemaVersion != 1
        let bad_schema = KaghazDocument {
            schema_version: 2,
            ..KaghazDocument::default()
        };
        let err = validate_document(&bad_schema).unwrap_err();
        assert_eq!(err.code(), AppErrorCode::UnsupportedSchema);

        // Zero sections
        let mut no_sections = KaghazDocument::default();
        no_sections.sections.clear();
        let err = validate_document(&no_sections).unwrap_err();
        assert_eq!(err.code(), AppErrorCode::ValidationError);

        // Invalid margins exceeding width
        let mut bad_margins = KaghazDocument::default();
        bad_margins.sections[0].page_setup.margins.left_twips = 8000;
        bad_margins.sections[0].page_setup.margins.right_twips = 5000;
        let err = validate_document(&bad_margins).unwrap_err();
        assert_eq!(err.code(), AppErrorCode::ValidationError);

        // Invalid heading levels 0 and 7
        for invalid_level in [0u8, 7u8] {
            let mut bad_heading = KaghazDocument::default();
            bad_heading.sections[0].blocks = vec![BlockNode::Heading(HeadingBlock {
                id: "h-bad".to_string(),
                level: invalid_level,
                style: ParagraphStyle::default(),
                inlines: vec![],
            })];
            let err = validate_document(&bad_heading).unwrap_err();
            assert_eq!(err.code(), AppErrorCode::ValidationError);
        }

        // Malformed hex colors
        for bad_hex in ["red", "#12345", "#GGGGGG", "0F172A"] {
            let mut bad_color = KaghazDocument::default();
            bad_color.sections[0].blocks = vec![BlockNode::Paragraph(ParagraphBlock {
                id: "p-color".to_string(),
                style: ParagraphStyle::default(),
                inlines: vec![InlineNode::Text(TextRun {
                    text: "hello".to_string(),
                    style: TextRunStyle {
                        color: Some(bad_hex.to_string()),
                        ..TextRunStyle::default()
                    },
                })],
            })];
            let err = validate_document(&bad_color).unwrap_err();
            assert_eq!(err.code(), AppErrorCode::ValidationError);
        }

        // Empty TableCell.blocks
        let mut empty_cell_doc = KaghazDocument::default();
        empty_cell_doc.sections[0].blocks = vec![BlockNode::Table(TableBlock {
            id: "tbl-1".to_string(),
            props: TableProps {
                bidi_visual: true,
                alignment: TextAlignment::Start,
                column_widths_twips: vec![4500],
                borders: None,
            },
            rows: vec![TableRow {
                id: "row-1".to_string(),
                is_header: false,
                height_twips: None,
                cells: vec![TableCell {
                    id: "cell-1".to_string(),
                    is_header: false,
                    col_span: 1,
                    row_span: 1,
                    width_twips: Some(4500),
                    vertical_align: None,
                    background_color: None,
                    borders: None,
                    padding_twips: None,
                    blocks: vec![],
                }],
            }],
        })];
        let err = validate_document(&empty_cell_doc).unwrap_err();
        assert_eq!(err.code(), AppErrorCode::ValidationError);
    }

    #[test]
    fn serializes_persian_lists_tables_and_special_inlines() {
        let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Rtl);
        doc.sections[0].blocks = vec![
            BlockNode::List(ListBlock {
                id: "list-1".to_string(),
                list_id: "1".to_string(),
                kind: ListKind::Ordered,
                number_format: Some(ListNumberFormat::Persian),
                start_index: Some(1),
                direction: TextDirection::Rtl,
                items: vec![ListItem {
                    id: "li-1".to_string(),
                    paragraph_style: ParagraphStyle::default(),
                    inlines: vec![
                        InlineNode::Text(TextRun {
                            text: "مورد اول".to_string(),
                            style: TextRunStyle::default(),
                        }),
                        InlineNode::Tab,
                        InlineNode::HardBreak,
                    ],
                    children: vec![ListBlock {
                        id: "list-2".to_string(),
                        list_id: "2".to_string(),
                        kind: ListKind::Bullet,
                        number_format: None,
                        start_index: None,
                        direction: TextDirection::Rtl,
                        items: vec![],
                    }],
                }],
            }),
            BlockNode::Table(TableBlock {
                id: "tbl-rtl".to_string(),
                props: TableProps {
                    bidi_visual: true,
                    alignment: TextAlignment::Start,
                    column_widths_twips: vec![4500, 4500],
                    borders: Some(TableBorders {
                        top: Some(BorderSpec {
                            style: BorderStyle::Single,
                            size_eighth_pt: 4,
                            color: "#CBD5E1".to_string(),
                        }),
                        ..TableBorders::default()
                    }),
                },
                rows: vec![TableRow {
                    id: "r-1".to_string(),
                    is_header: true,
                    height_twips: Some(400),
                    cells: vec![TableCell {
                        id: "c-1".to_string(),
                        is_header: true,
                        col_span: 2,
                        row_span: 1,
                        width_twips: Some(9000),
                        vertical_align: Some(VerticalAlignment::Center),
                        background_color: Some("#F1F5F9".to_string()),
                        borders: None,
                        padding_twips: Some(CellPadding {
                            top_twips: 80,
                            right_twips: 120,
                            bottom_twips: 80,
                            left_twips: 120,
                        }),
                        blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                            id: "p-in-cell".to_string(),
                            style: ParagraphStyle::default(),
                            inlines: vec![],
                        })],
                    }],
                }],
            }),
        ];

        validate_document(&doc).expect("complex document is valid");
        let json = serde_json::to_string(&doc).expect("serializes cleanly");
        assert!(json.contains(r#""type":"list""#));
        assert!(json.contains(r#""numberFormat":"persian""#));
        assert!(json.contains(r#""type":"tab""#));
        assert!(json.contains(r#""type":"hardBreak""#));
        assert!(json.contains(r#""bidiVisual":true"#));

        let roundtripped: KaghazDocument = serde_json::from_str(&json).expect("deserializes cleanly");
        assert_eq!(roundtripped, doc);
    }
}
