//! Deterministic `.docx` (ECMA-376 OOXML) test fixture builder and canonical generators.
//!
//! Used by `fixtures_smoke_test` and downstream parser/round-trip integration tests.

use std::fs;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Collection of intentionally corrupted `.docx` byte payloads for negative parser tests.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CorruptedFixtures {
    /// Truncated non-ZIP byte sequence that fails archive opening.
    pub truncated_non_zip: Vec<u8>,
    /// Valid ZIP archive missing the required `word/document.xml` part.
    pub missing_document_xml: Vec<u8>,
    /// Valid ZIP archive whose `word/document.xml` contains unclosed/malformed XML tags.
    pub malformed_xml: Vec<u8>,
}

/// Programmatic builder for assembling deterministic `.docx` ZIP packages in memory.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DocxFixtureBuilder {
    content_types_xml: String,
    root_rels_xml: String,
    core_props_xml: Option<String>,
    styles_xml: Option<String>,
    numbering_xml: Option<String>,
    document_rels_xml: Option<String>,
    document_xml: Option<String>,
}

#[allow(dead_code)]
impl DocxFixtureBuilder {
    /// Create a new builder pre-populated with baseline `[Content_Types].xml`,
    /// `_rels/.rels`, `docProps/core.xml`, and `word/styles.xml`.
    pub fn new(title: &str, language: &str) -> Self {
        Self {
            content_types_xml: build_content_types_xml(false),
            root_rels_xml: default_root_rels_xml(),
            core_props_xml: Some(build_core_props_xml(title, "Kaghaz QA", language)),
            styles_xml: Some(default_styles_xml()),
            numbering_xml: None,
            document_rels_xml: None,
            document_xml: None,
        }
    }

    /// Set the `word/document.xml` payload.
    pub fn document_xml(mut self, xml: impl Into<String>) -> Self {
        self.document_xml = Some(xml.into());
        self
    }

    /// Attach `word/numbering.xml` and update `[Content_Types].xml` accordingly.
    pub fn numbering_xml(mut self, xml: impl Into<String>) -> Self {
        self.numbering_xml = Some(xml.into());
        self.content_types_xml = build_content_types_xml(true);
        self
    }

    /// Attach `word/_rels/document.xml.rels`.
    pub fn document_rels_xml(mut self, xml: impl Into<String>) -> Self {
        self.document_rels_xml = Some(xml.into());
        self
    }

    /// Override `word/styles.xml`.
    pub fn styles_xml(mut self, xml: impl Into<String>) -> Self {
        self.styles_xml = Some(xml.into());
        self
    }

    /// Omit `word/document.xml` (for negative test cases).
    pub fn without_document_xml(mut self) -> Self {
        self.document_xml = None;
        self
    }

    /// Assemble all configured OOXML parts into a deflated `.docx` ZIP archive in memory.
    pub fn build_bytes(self) -> Vec<u8> {
        let buffer = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(buffer);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        write_zip_entry(&mut zip, "[Content_Types].xml", &self.content_types_xml, options);
        write_zip_entry(&mut zip, "_rels/.rels", &self.root_rels_xml, options);

        if let Some(core) = &self.core_props_xml {
            write_zip_entry(&mut zip, "docProps/core.xml", core, options);
        }
        if let Some(styles) = &self.styles_xml {
            write_zip_entry(&mut zip, "word/styles.xml", styles, options);
        }
        if let Some(numbering) = &self.numbering_xml {
            write_zip_entry(&mut zip, "word/numbering.xml", numbering, options);
        }
        if let Some(doc_rels) = &self.document_rels_xml {
            write_zip_entry(&mut zip, "word/_rels/document.xml.rels", doc_rels, options);
        }
        if let Some(document) = &self.document_xml {
            write_zip_entry(&mut zip, "word/document.xml", document, options);
        }

        let cursor = zip.finish().expect("failed to finalize fixture zip archive");
        cursor.into_inner()
    }
}

fn write_zip_entry(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    path: &str,
    contents: &str,
    options: SimpleFileOptions,
) {
    zip.start_file(path, options)
        .unwrap_or_else(|e| panic!("failed to start zip entry {path}: {e}"));
    zip.write_all(contents.as_bytes())
        .unwrap_or_else(|e| panic!("failed to write zip entry {path}: {e}"));
}

/// Write a fixture byte slice into a fresh `TempDir` and return `(TempDir, file_path)`.
#[allow(dead_code)]
pub fn write_fixture_to_tempdir(
    bytes: &[u8],
    file_name: &str,
) -> std::io::Result<(TempDir, PathBuf)> {
    let dir = TempDir::new()?;
    let path = dir.path().join(file_name);
    fs::write(&path, bytes)?;
    Ok((dir, path))
}

fn wrap_document_body(body_xml: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{W_NS}" xmlns:r="{R_NS}">
  <w:body>
{body_xml}
  </w:body>
</w:document>
"#
    )
}

fn build_content_types_xml(include_numbering: bool) -> String {
    let numbering_override = if include_numbering {
        "\n  <Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>"
    } else {
        ""
    };

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
  <Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>{numbering_override}
</Types>
"#
    )
}

fn default_root_rels_xml() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>
</Relationships>
"#
    .to_string()
}

fn build_core_props_xml(title: &str, author: &str, language: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <dc:title>{title}</dc:title>
  <dc:creator>{author}</dc:creator>
  <dc:language>{language}</dc:language>
  <dcterms:created xsi:type="dcterms:W3CDTF">2026-01-01T00:00:00Z</dcterms:created>
  <dcterms:modified xsi:type="dcterms:W3CDTF">2026-01-01T00:00:00Z</dcterms:modified>
</cp:coreProperties>
"#
    )
}

fn default_styles_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{W_NS}">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="Inter" w:hAnsi="Inter" w:cs="Vazirmatn"/>
        <w:sz w:val="22"/>
        <w:szCs w:val="24"/>
      </w:rPr>
    </w:rPrDefault>
    <w:pPrDefault>
      <w:pPr>
        <w:spacing w:after="160" w:line="276" w:lineRule="auto"/>
      </w:pPr>
    </w:pPrDefault>
  </w:docDefaults>
  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
    <w:name w:val="Normal"/>
    <w:qFormat/>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Title">
    <w:name w:val="Title"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:rPr>
      <w:b/>
      <w:bCs/>
      <w:sz w:val="40"/>
      <w:szCs w:val="40"/>
    </w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:outlineLvl w:val="0"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:bCs/>
      <w:sz w:val="36"/>
      <w:szCs w:val="36"/>
    </w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading2">
    <w:name w:val="heading 2"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:outlineLvl w:val="1"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:bCs/>
      <w:sz w:val="30"/>
      <w:szCs w:val="30"/>
    </w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading3">
    <w:name w:val="heading 3"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:outlineLvl w:val="2"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:bCs/>
      <w:sz w:val="26"/>
      <w:szCs w:val="26"/>
    </w:rPr>
  </w:style>
</w:styles>
"#
    )
}

fn build_document_rels_xml(include_numbering: bool, external_links: &[(&str, &str)]) -> String {
    let mut entries = String::from(
        "  <Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>",
    );

    if include_numbering {
        entries.push_str(
            "\n  <Relationship Id=\"rIdNumbering\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>",
        );
    }

    for (rel_id, target_url) in external_links {
        entries.push_str(&format!(
            "\n  <Relationship Id=\"{rel_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{target_url}\" TargetMode=\"External\"/>"
        ));
    }

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{entries}
</Relationships>
"#
    )
}

/// Fixture 1: Minimal A4 LTR English document with a title and body paragraph.
#[allow(dead_code)]
pub fn fixture_minimal_ltr() -> Vec<u8> {
    let body = r#"    <w:p>
      <w:pPr>
        <w:pStyle w:val="Title"/>
        <w:jc w:val="start"/>
      </w:pPr>
      <w:r>
        <w:t>Kaghaz Minimal LTR Fixture</w:t>
      </w:r>
    </w:p>
    <w:p>
      <w:pPr>
        <w:pStyle w:val="Normal"/>
        <w:jc w:val="start"/>
      </w:pPr>
      <w:r>
        <w:t>This is a deterministic A4 portrait English body paragraph for baseline OOXML parsing.</w:t>
      </w:r>
    </w:p>
    <w:sectPr>
      <w:pgSz w:w="11906" w:h="16838"/>
      <w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720"/>
    </w:sectPr>"#;

    DocxFixtureBuilder::new("Kaghaz Minimal LTR Fixture", "en-US")
        .document_xml(wrap_document_body(body))
        .build_bytes()
}

/// Fixture 2: Persian RTL + embedded LTR mixed BiDi document preserving U+200C (ZWNJ),
/// `<w:bidi/>`, `<w:rFonts w:cs="Vazirmatn"/>`, `<w:szCs w:val="28"/>`, and `<w:rtl/>`.
#[allow(dead_code)]
pub fn fixture_persian_bidi_mixed() -> Vec<u8> {
    let body = concat!(
        "    <w:p>\n",
        "      <w:pPr>\n",
        "        <w:pStyle w:val=\"Heading1\"/>\n",
        "        <w:bidi/>\n",
        "        <w:jc w:val=\"start\"/>\n",
        "      </w:pPr>\n",
        "      <w:r>\n",
        "        <w:rPr>\n",
        "          <w:rFonts w:cs=\"Vazirmatn\"/>\n",
        "          <w:sz w:val=\"32\"/>\n",
        "          <w:szCs w:val=\"32\"/>\n",
        "          <w:rtl/>\n",
        "        </w:rPr>\n",
        "        <w:t>گزارش واژه\u{200c}پرداز کاغذ</w:t>\n",
        "      </w:r>\n",
        "    </w:p>\n",
        "    <w:p>\n",
        "      <w:pPr>\n",
        "        <w:bidi/>\n",
        "        <w:jc w:val=\"start\"/>\n",
        "      </w:pPr>\n",
        "      <w:r>\n",
        "        <w:rPr>\n",
        "          <w:rFonts w:cs=\"Vazirmatn\"/>\n",
        "          <w:sz w:val=\"24\"/>\n",
        "          <w:szCs w:val=\"28\"/>\n",
        "          <w:rtl/>\n",
        "        </w:rPr>\n",
        "        <w:t xml:space=\"preserve\">من با واژه\u{200c}پرداز کاغذ به خانه می\u{200c}روم و موتور آن با </w:t>\n",
        "      </w:r>\n",
        "      <w:r>\n",
        "        <w:rPr>\n",
        "          <w:rFonts w:ascii=\"Inter\" w:hAnsi=\"Inter\" w:cs=\"Vazirmatn\"/>\n",
        "          <w:sz w:val=\"24\"/>\n",
        "          <w:szCs w:val=\"28\"/>\n",
        "        </w:rPr>\n",
        "        <w:t>Rust + Tauri v2</w:t>\n",
        "      </w:r>\n",
        "      <w:r>\n",
        "        <w:rPr>\n",
        "          <w:rFonts w:cs=\"Vazirmatn\"/>\n",
        "          <w:sz w:val=\"24\"/>\n",
        "          <w:szCs w:val=\"28\"/>\n",
        "          <w:rtl/>\n",
        "        </w:rPr>\n",
        "        <w:t xml:space=\"preserve\"> ساخته شده است.</w:t>\n",
        "      </w:r>\n",
        "    </w:p>\n",
        "    <w:sectPr>\n",
        "      <w:pgSz w:w=\"11906\" w:h=\"16838\"/>\n",
        "      <w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\"/>\n",
        "      <w:bidi/>\n",
        "    </w:sectPr>"
    );

    DocxFixtureBuilder::new("گزارش واژه‌پرداز کاغذ", "fa-IR")
        .document_xml(wrap_document_body(body))
        .build_bytes()
}

/// Fixture 3: Headings H1-H3, rich inline formatting, hex colors, custom spacing/indents,
/// and an external hyperlink paired with `word/_rels/document.xml.rels`.
#[allow(dead_code)]
pub fn fixture_rich_formatting_headings() -> Vec<u8> {
    let body = r#"    <w:p>
      <w:pPr>
        <w:pStyle w:val="Heading1"/>
        <w:spacing w:before="240" w:after="160" w:line="276" w:lineRule="auto"/>
      </w:pPr>
      <w:r>
        <w:rPr>
          <w:color w:val="0F172A"/>
        </w:rPr>
        <w:t>Chapter One: Rich Typography</w:t>
      </w:r>
    </w:p>
    <w:p>
      <w:pPr>
        <w:pStyle w:val="Heading2"/>
        <w:spacing w:before="200" w:after="120" w:line="276" w:lineRule="auto"/>
      </w:pPr>
      <w:r>
        <w:t>Section 1.1 Inline Marks</w:t>
      </w:r>
    </w:p>
    <w:p>
      <w:pPr>
        <w:pStyle w:val="Heading3"/>
        <w:spacing w:before="160" w:after="100" w:line="276" w:lineRule="auto"/>
      </w:pPr>
      <w:r>
        <w:t>Subsection 1.1.1 Spacing &amp; Indents</w:t>
      </w:r>
    </w:p>
    <w:p>
      <w:pPr>
        <w:jc w:val="both"/>
        <w:spacing w:before="120" w:after="200" w:line="360" w:lineRule="auto"/>
        <w:ind w:left="720" w:right="360" w:firstLine="360"/>
      </w:pPr>
      <w:r>
        <w:rPr>
          <w:b/>
          <w:bCs/>
          <w:color w:val="0F172A"/>
        </w:rPr>
        <w:t xml:space="preserve">Bold </w:t>
      </w:r>
      <w:r>
        <w:rPr>
          <w:i/>
          <w:iCs/>
        </w:rPr>
        <w:t xml:space="preserve">Italic </w:t>
      </w:r>
      <w:r>
        <w:rPr>
          <w:u w:val="single"/>
        </w:rPr>
        <w:t xml:space="preserve">Underlined </w:t>
      </w:r>
      <w:r>
        <w:rPr>
          <w:strike/>
        </w:rPr>
        <w:t xml:space="preserve">Struck </w:t>
      </w:r>
      <w:r>
        <w:rPr>
          <w:highlight w:val="yellow"/>
          <w:shd w:val="clear" w:color="auto" w:fill="FEF08A"/>
        </w:rPr>
        <w:t xml:space="preserve">Highlighted </w:t>
      </w:r>
      <w:hyperlink r:id="rId1" w:tooltip="Kaghaz Documentation">
        <w:r>
          <w:rPr>
            <w:u w:val="single"/>
            <w:color w:val="0F172A"/>
          </w:rPr>
          <w:t>Kaghaz Docs</w:t>
        </w:r>
      </w:hyperlink>
    </w:p>
    <w:sectPr>
      <w:pgSz w:w="11906" w:h="16838"/>
      <w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720"/>
    </w:sectPr>"#;

    let doc_rels = build_document_rels_xml(false, &[("rId1", "https://kaghaz.dev/docs")]);

    DocxFixtureBuilder::new("Rich Formatting & Headings", "en-US")
        .document_rels_xml(doc_rels)
        .document_xml(wrap_document_body(body))
        .build_bytes()
}

/// Fixture 4: Nested bullet + Persian-numbered (`hindiNumbers`) lists backed by `word/numbering.xml`,
/// plus a 3x3 RTL table (`<w:bidiVisual/>`, `tblGrid`, `gridSpan`, `vMerge`, and cell shading).
#[allow(dead_code)]
pub fn fixture_lists_and_tables() -> Vec<u8> {
    let numbering_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="{W_NS}">
  <w:abstractNum w:abstractNumId="1">
    <w:lvl w:ilvl="0">
      <w:start w:val="1"/>
      <w:numFmt w:val="bullet"/>
      <w:lvlText w:val="•"/>
      <w:lvlJc w:val="left"/>
      <w:pPr>
        <w:ind w:left="720" w:hanging="360"/>
      </w:pPr>
    </w:lvl>
    <w:lvl w:ilvl="1">
      <w:start w:val="1"/>
      <w:numFmt w:val="bullet"/>
      <w:lvlText w:val="◦"/>
      <w:lvlJc w:val="left"/>
      <w:pPr>
        <w:ind w:left="1440" w:hanging="360"/>
      </w:pPr>
    </w:lvl>
  </w:abstractNum>
  <w:abstractNum w:abstractNumId="2">
    <w:lvl w:ilvl="0">
      <w:start w:val="1"/>
      <w:numFmt w:val="hindiNumbers"/>
      <w:lvlText w:val="%1."/>
      <w:lvlJc w:val="right"/>
      <w:pPr>
        <w:ind w:left="720" w:hanging="360"/>
      </w:pPr>
    </w:lvl>
    <w:lvl w:ilvl="1">
      <w:start w:val="1"/>
      <w:numFmt w:val="hindiNumbers"/>
      <w:lvlText w:val="%2."/>
      <w:lvlJc w:val="right"/>
      <w:pPr>
        <w:ind w:left="1440" w:hanging="360"/>
      </w:pPr>
    </w:lvl>
  </w:abstractNum>
  <w:num w:numId="1">
    <w:abstractNumId w:val="1"/>
  </w:num>
  <w:num w:numId="2">
    <w:abstractNumId w:val="2"/>
  </w:num>
</w:numbering>
"#
    );

    let body = concat!(
        "    <w:p>\n",
        "      <w:pPr>\n",
        "        <w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>\n",
        "      </w:pPr>\n",
        "      <w:r><w:t>Top-level bullet item</w:t></w:r>\n",
        "    </w:p>\n",
        "    <w:p>\n",
        "      <w:pPr>\n",
        "        <w:numPr><w:ilvl w:val=\"1\"/><w:numId w:val=\"1\"/></w:numPr>\n",
        "      </w:pPr>\n",
        "      <w:r><w:t>Nested bullet sub-item</w:t></w:r>\n",
        "    </w:p>\n",
        "    <w:p>\n",
        "      <w:pPr>\n",
        "        <w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"2\"/></w:numPr>\n",
        "        <w:bidi/>\n",
        "      </w:pPr>\n",
        "      <w:r><w:rPr><w:rFonts w:cs=\"Vazirmatn\"/><w:rtl/></w:rPr><w:t>مورد اول فهرست فارسی</w:t></w:r>\n",
        "    </w:p>\n",
        "    <w:p>\n",
        "      <w:pPr>\n",
        "        <w:numPr><w:ilvl w:val=\"1\"/><w:numId w:val=\"2\"/></w:numPr>\n",
        "        <w:bidi/>\n",
        "      </w:pPr>\n",
        "      <w:r><w:rPr><w:rFonts w:cs=\"Vazirmatn\"/><w:rtl/></w:rPr><w:t>زیرمورد اول</w:t></w:r>\n",
        "    </w:p>\n",
        "    <w:p>\n",
        "      <w:pPr>\n",
        "        <w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"2\"/></w:numPr>\n",
        "        <w:bidi/>\n",
        "      </w:pPr>\n",
        "      <w:r><w:rPr><w:rFonts w:cs=\"Vazirmatn\"/><w:rtl/></w:rPr><w:t>مورد دوم فهرست فارسی</w:t></w:r>\n",
        "    </w:p>\n",
        "    <w:tbl>\n",
        "      <w:tblPr>\n",
        "        <w:bidiVisual/>\n",
        "        <w:jc w:val=\"start\"/>\n",
        "        <w:tblBorders>\n",
        "          <w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\n",
        "          <w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\n",
        "          <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\n",
        "          <w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\n",
        "          <w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\n",
        "          <w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\n",
        "        </w:tblBorders>\n",
        "      </w:tblPr>\n",
        "      <w:tblGrid>\n",
        "        <w:gridCol w:w=\"3000\"/>\n",
        "        <w:gridCol w:w=\"3000\"/>\n",
        "        <w:gridCol w:w=\"3000\"/>\n",
        "      </w:tblGrid>\n",
        "      <w:tr>\n",
        "        <w:trPr><w:tblHeader/></w:trPr>\n",
        "        <w:tc>\n",
        "          <w:tcPr>\n",
        "            <w:tcW w:w=\"3000\" w:type=\"dxa\"/>\n",
        "            <w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F1F5F9\"/>\n",
        "          </w:tcPr>\n",
        "          <w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:b/><w:bCs/><w:rtl/></w:rPr><w:t>ستون یک</w:t></w:r></w:p>\n",
        "        </w:tc>\n",
        "        <w:tc>\n",
        "          <w:tcPr>\n",
        "            <w:tcW w:w=\"3000\" w:type=\"dxa\"/>\n",
        "            <w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F1F5F9\"/>\n",
        "          </w:tcPr>\n",
        "          <w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:b/><w:bCs/><w:rtl/></w:rPr><w:t>ستون دو</w:t></w:r></w:p>\n",
        "        </w:tc>\n",
        "        <w:tc>\n",
        "          <w:tcPr>\n",
        "            <w:tcW w:w=\"3000\" w:type=\"dxa\"/>\n",
        "            <w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F1F5F9\"/>\n",
        "          </w:tcPr>\n",
        "          <w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:b/><w:bCs/><w:rtl/></w:rPr><w:t>ستون سه</w:t></w:r></w:p>\n",
        "        </w:tc>\n",
        "      </w:tr>\n",
        "      <w:tr>\n",
        "        <w:tc>\n",
        "          <w:tcPr>\n",
        "            <w:tcW w:w=\"6000\" w:type=\"dxa\"/>\n",
        "            <w:gridSpan w:val=\"2\"/>\n",
        "          </w:tcPr>\n",
        "          <w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>سلول ادغام\u{200c}شده افقی</w:t></w:r></w:p>\n",
        "        </w:tc>\n",
        "        <w:tc>\n",
        "          <w:tcPr>\n",
        "            <w:tcW w:w=\"3000\" w:type=\"dxa\"/>\n",
        "            <w:vMerge w:val=\"restart\"/>\n",
        "          </w:tcPr>\n",
        "          <w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>سلول ادغام عمودی</w:t></w:r></w:p>\n",
        "        </w:tc>\n",
        "      </w:tr>\n",
        "      <w:tr>\n",
        "        <w:tc>\n",
        "          <w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr>\n",
        "          <w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>ردیف ۳ - ۱</w:t></w:r></w:p>\n",
        "        </w:tc>\n",
        "        <w:tc>\n",
        "          <w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr>\n",
        "          <w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>ردیف ۳ - ۲</w:t></w:r></w:p>\n",
        "        </w:tc>\n",
        "        <w:tc>\n",
        "          <w:tcPr>\n",
        "            <w:tcW w:w=\"3000\" w:type=\"dxa\"/>\n",
        "            <w:vMerge w:val=\"continue\"/>\n",
        "          </w:tcPr>\n",
        "          <w:p/>\n",
        "        </w:tc>\n",
        "      </w:tr>\n",
        "    </w:tbl>\n",
        "    <w:sectPr>\n",
        "      <w:pgSz w:w=\"11906\" w:h=\"16838\"/>\n",
        "      <w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\"/>\n",
        "      <w:bidi/>\n",
        "    </w:sectPr>"
    );

    let doc_rels = build_document_rels_xml(true, &[]);

    DocxFixtureBuilder::new("Lists and RTL Tables", "fa-IR")
        .numbering_xml(numbering_xml)
        .document_rels_xml(doc_rels)
        .document_xml(wrap_document_body(body))
        .build_bytes()
}

/// Fixture 5: Corrupted archive variants for negative testing.
#[allow(dead_code)]
pub fn fixture_corrupted_archives() -> CorruptedFixtures {
    let truncated_non_zip = b"PK\x03\x04\x14\x00\x00\x00\x08\x00corrupted-non-zip-truncated".to_vec();

    let missing_document_xml = DocxFixtureBuilder::new("Missing Document XML", "en-US")
        .without_document_xml()
        .build_bytes();

    let malformed_doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{W_NS}">
  <w:body>
    <w:p>
      <w:r>
        <w:t>Unclosed run tag
      </w:t>
    </w:p>
  </w:body>
</w:document>
"#
    );

    let malformed_xml = DocxFixtureBuilder::new("Malformed Document XML", "en-US")
        .document_xml(malformed_doc_xml)
        .build_bytes();

    CorruptedFixtures {
        truncated_non_zip,
        missing_document_xml,
        malformed_xml,
    }
}
