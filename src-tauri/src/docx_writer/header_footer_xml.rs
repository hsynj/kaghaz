//! Generates `word/headerN.xml` and `word/footerN.xml` OOXML parts.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use std::collections::HashMap;
use std::io::Cursor;

use crate::document_model::{KaghazDocument, PageSetup, TextDirection};
use crate::error::AppError;

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Serialized header or footer OOXML part for one document section.
#[derive(Debug, Clone)]
pub struct HeaderFooterPart {
    pub rid: String,
    pub rel_target: String,
    pub zip_path: String,
    pub override_part_name: String,
    pub xml: String,
}

/// Collected header and footer parts keyed by section index (`0..sections.len()`).
#[derive(Debug, Clone, Default)]
pub struct HeaderFooterRegistry {
    headers: Vec<HeaderFooterPart>,
    footers: Vec<HeaderFooterPart>,
    section_to_header_rid: HashMap<usize, String>,
    section_to_footer_rid: HashMap<usize, String>,
}

impl HeaderFooterRegistry {
    /// Collects header/footer XML parts for all sections that specify header text,
    /// footer text, or `show_page_numbers`.
    pub fn collect(doc: &KaghazDocument) -> Result<Self, AppError> {
        let mut reg = Self::default();

        for (sec_idx, section) in doc.sections.iter().enumerate() {
            let setup = &section.page_setup;

            if let Some(header_txt) = setup
                .header_text
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
            {
                let idx = reg.headers.len() + 1;
                let rid = format!("rIdHdr{idx}");
                let rel_target = format!("header{idx}.xml");
                let zip_path = format!("word/header{idx}.xml");
                let override_part_name = format!("/word/header{idx}.xml");
                let xml = build_header_xml(header_txt, setup)?;
                reg.section_to_header_rid.insert(sec_idx, rid.clone());
                reg.headers.push(HeaderFooterPart {
                    rid,
                    rel_target,
                    zip_path,
                    override_part_name,
                    xml,
                });
            }

            let footer_txt = setup
                .footer_text
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty());
            let show_page_nums = setup.show_page_numbers == Some(true);

            if footer_txt.is_some() || show_page_nums {
                let idx = reg.footers.len() + 1;
                let rid = format!("rIdFtr{idx}");
                let rel_target = format!("footer{idx}.xml");
                let zip_path = format!("word/footer{idx}.xml");
                let override_part_name = format!("/word/footer{idx}.xml");
                let xml = build_footer_xml(footer_txt, show_page_nums, setup)?;
                reg.section_to_footer_rid.insert(sec_idx, rid.clone());
                reg.footers.push(HeaderFooterPart {
                    rid,
                    rel_target,
                    zip_path,
                    override_part_name,
                    xml,
                });
            }
        }

        Ok(reg)
    }

    pub fn header_rid_for_section(&self, section_index: usize) -> Option<&str> {
        self.section_to_header_rid
            .get(&section_index)
            .map(String::as_str)
    }

    pub fn footer_rid_for_section(&self, section_index: usize) -> Option<&str> {
        self.section_to_footer_rid
            .get(&section_index)
            .map(String::as_str)
    }

    pub fn headers(&self) -> &[HeaderFooterPart] {
        &self.headers
    }

    pub fn footers(&self) -> &[HeaderFooterPart] {
        &self.footers
    }
}

fn build_header_xml(text: &str, setup: &PageSetup) -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("w:hdr");
    root.push_attribute(("xmlns:w", W_NS));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;

    let is_rtl = setup.default_direction == TextDirection::Rtl
        || (setup.default_direction == TextDirection::Auto && contains_rtl_chars(text));

    writer
        .write_event(Event::Start(BytesStart::new("w:p")))
        .map_err(xml_err)?;
    write_hf_p_pr(&mut writer, is_rtl)?;
    write_hf_text_run(&mut writer, text, is_rtl)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:p")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("w:hdr")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in word/header.xml", e.to_string()))
}

fn build_footer_xml(
    text: Option<&str>,
    show_page_numbers: bool,
    setup: &PageSetup,
) -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("w:ftr");
    root.push_attribute(("xmlns:w", W_NS));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;

    let is_rtl = setup.default_direction == TextDirection::Rtl
        || (setup.default_direction == TextDirection::Auto
            && text.is_some_and(contains_rtl_chars));

    writer
        .write_event(Event::Start(BytesStart::new("w:p")))
        .map_err(xml_err)?;
    write_hf_p_pr(&mut writer, is_rtl)?;

    if let Some(footer_txt) = text {
        write_hf_text_run(&mut writer, footer_txt, is_rtl)?;
        if show_page_numbers {
            write_hf_text_run(&mut writer, " | ", false)?;
        }
    }

    if show_page_numbers {
        let mut fld = BytesStart::new("w:fldSimple");
        fld.push_attribute(("w:instr", "PAGE"));
        writer.write_event(Event::Start(fld)).map_err(xml_err)?;
        write_hf_text_run(&mut writer, "1", is_rtl)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:fldSimple")))
            .map_err(xml_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:p")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("w:ftr")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in word/footer.xml", e.to_string()))
}

fn write_hf_p_pr(writer: &mut Writer<Cursor<Vec<u8>>>, is_rtl: bool) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:pPr")))
        .map_err(xml_err)?;
    if is_rtl {
        writer
            .write_event(Event::Empty(BytesStart::new("w:bidi")))
            .map_err(xml_err)?;
    }
    let mut jc = BytesStart::new("w:jc");
    jc.push_attribute(("w:val", if is_rtl { "right" } else { "left" }));
    writer.write_event(Event::Empty(jc)).map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:pPr")))
        .map_err(xml_err)
}

fn write_hf_text_run(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    text: &str,
    is_rtl: bool,
) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:r")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("w:rPr")))
        .map_err(xml_err)?;
    let mut r_fonts = BytesStart::new("w:rFonts");
    r_fonts.push_attribute(("w:ascii", "Inter"));
    r_fonts.push_attribute(("w:hAnsi", "Inter"));
    r_fonts.push_attribute(("w:cs", "Vazirmatn"));
    writer.write_event(Event::Empty(r_fonts)).map_err(xml_err)?;
    let mut sz = BytesStart::new("w:sz");
    sz.push_attribute(("w:val", "18")); // 9pt
    writer.write_event(Event::Empty(sz)).map_err(xml_err)?;
    let mut sz_cs = BytesStart::new("w:szCs");
    sz_cs.push_attribute(("w:val", "18"));
    writer.write_event(Event::Empty(sz_cs)).map_err(xml_err)?;
    if is_rtl {
        writer
            .write_event(Event::Empty(BytesStart::new("w:rtl")))
            .map_err(xml_err)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("w:rPr")))
        .map_err(xml_err)?;

    let mut t = BytesStart::new("w:t");
    if text.starts_with(char::is_whitespace)
        || text.ends_with(char::is_whitespace)
        || text.contains("  ")
    {
        t.push_attribute(("xml:space", "preserve"));
    }
    writer.write_event(Event::Start(t)).map_err(xml_err)?;
    writer
        .write_event(Event::Text(BytesText::new(text)))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:t")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("w:r")))
        .map_err(xml_err)
}

fn contains_rtl_chars(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x0590..=0x05FF
                | 0x0600..=0x06FF
                | 0x0750..=0x077F
                | 0x08A0..=0x08FF
                | 0xFB50..=0xFDFF
                | 0xFE70..=0xFEFF
        )
    })
}

fn xml_err(err: std::io::Error) -> AppError {
    AppError::internal_with_details("Failed writing header/footer XML", err.to_string())
}
