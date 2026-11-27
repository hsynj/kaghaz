//! Parser for `word/header*.xml` and `word/footer*.xml` OOXML parts.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::error::AppError;

/// Safety cap on XML events parsed from a single header/footer part to prevent runaway loops.
const MAX_HF_XML_EVENTS: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ComplexFieldPhase {
    None,
    Instr,
    Result,
}

/// Extracts plain text across paragraphs inside `word/header*.xml`.
pub fn parse_header_xml(xml: &str) -> Result<Option<String>, AppError> {
    let (text, _) = parse_header_or_footer_xml(xml, false)?;
    Ok(text)
}

/// Extracts plain text and `PAGE` field presence from `word/footer*.xml`.
pub fn parse_footer_xml(xml: &str) -> Result<(Option<String>, bool), AppError> {
    parse_header_or_footer_xml(xml, true)
}

fn parse_header_or_footer_xml(
    xml: &str,
    detect_page_field: bool,
) -> Result<(Option<String>, bool), AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut buf = Vec::new();
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current_para = String::new();
    let mut p_depth: usize = 0;
    let mut fallback_depth: usize = 0;
    let mut in_t = false;
    let mut in_instr_text = false;
    let mut simple_page_depth: usize = 0;
    let mut complex_phase = ComplexFieldPhase::None;
    let mut complex_instr_buf = String::new();
    let mut has_page_numbers = false;
    let mut event_count: usize = 0;

    loop {
        event_count = event_count.saturating_add(1);
        if event_count > MAX_HF_XML_EVENTS {
            return Err(AppError::malformed_ooxml_with_details(
                "Header/footer XML exceeded maximum allowed XML event count",
                format!("Exceeded {MAX_HF_XML_EVENTS} XML events"),
            ));
        }

        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());
                if name == b"Fallback" {
                    fallback_depth = fallback_depth.saturating_add(1);
                } else if fallback_depth == 0 {
                    match name {
                        b"p" => {
                            if p_depth > 0 {
                                // Flush outer paragraph prefix before entering nested text-box <w:p>
                                let trimmed = current_para.trim();
                                if !trimmed.is_empty() {
                                    paragraphs.push(trimmed.to_string());
                                    current_para.clear();
                                }
                            } else {
                                current_para.clear();
                            }
                            p_depth = p_depth.saturating_add(1);
                        }
                        b"fldSimple" if p_depth > 0 => {
                            let instr = attr_val(&e, &reader, b"instr")?.unwrap_or_default();
                            if detect_page_field && is_page_instruction(&instr) {
                                has_page_numbers = true;
                                simple_page_depth = simple_page_depth.saturating_add(1);
                            } else if simple_page_depth > 0 {
                                simple_page_depth = simple_page_depth.saturating_add(1);
                            }
                        }
                        b"fldChar" if p_depth > 0 => {
                            update_complex_phase(
                                &e,
                                &reader,
                                &mut complex_phase,
                                &mut complex_instr_buf,
                                detect_page_field,
                                &mut has_page_numbers,
                            )?;
                        }
                        b"instrText" if p_depth > 0 => {
                            in_instr_text = true;
                        }
                        b"t" if p_depth > 0 => {
                            in_t = true;
                        }
                        b"tab"
                            if p_depth > 0
                                && !is_suppressed(
                                    simple_page_depth,
                                    complex_phase,
                                    &complex_instr_buf,
                                ) =>
                        {
                            current_para.push('\t');
                        }
                        b"br"
                            if p_depth > 0
                                && !is_suppressed(
                                    simple_page_depth,
                                    complex_phase,
                                    &complex_instr_buf,
                                ) =>
                        {
                            current_para.push('\n');
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                if fallback_depth == 0 {
                    let raw_name = e.name();
                    let name = local_name(raw_name.as_ref());
                    match name {
                        b"fldSimple" if p_depth > 0 => {
                            let instr = attr_val(&e, &reader, b"instr")?.unwrap_or_default();
                            if detect_page_field && is_page_instruction(&instr) {
                                has_page_numbers = true;
                            }
                        }
                        b"fldChar" if p_depth > 0 => {
                            update_complex_phase(
                                &e,
                                &reader,
                                &mut complex_phase,
                                &mut complex_instr_buf,
                                detect_page_field,
                                &mut has_page_numbers,
                            )?;
                        }
                        b"tab"
                            if p_depth > 0
                                && !is_suppressed(
                                    simple_page_depth,
                                    complex_phase,
                                    &complex_instr_buf,
                                ) =>
                        {
                            current_para.push('\t');
                        }
                        b"br"
                            if p_depth > 0
                                && !is_suppressed(
                                    simple_page_depth,
                                    complex_phase,
                                    &complex_instr_buf,
                                ) =>
                        {
                            current_para.push('\n');
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if fallback_depth == 0 && (in_instr_text || in_t) {
                    let decoded = match e.unescape() {
                        Ok(cow) => cow.into_owned(),
                        Err(_) => String::from_utf8_lossy(e.as_ref()).into_owned(),
                    };
                    if in_instr_text {
                        complex_instr_buf.push_str(&decoded);
                        if detect_page_field && is_page_instruction(&complex_instr_buf) {
                            has_page_numbers = true;
                        }
                    } else if in_t
                        && !is_suppressed(simple_page_depth, complex_phase, &complex_instr_buf)
                    {
                        current_para.push_str(&decoded);
                    }
                }
            }
            Ok(Event::CData(e)) => {
                if fallback_depth == 0 && (in_instr_text || in_t) {
                    let decoded = std::str::from_utf8(e.as_ref()).map_err(|err| {
                        AppError::malformed_ooxml_with_details(
                            "Invalid UTF-8 CDATA in header/footer XML",
                            err.to_string(),
                        )
                    })?;
                    if in_instr_text {
                        complex_instr_buf.push_str(decoded);
                        if detect_page_field && is_page_instruction(&complex_instr_buf) {
                            has_page_numbers = true;
                        }
                    } else if in_t
                        && !is_suppressed(simple_page_depth, complex_phase, &complex_instr_buf)
                    {
                        current_para.push_str(decoded);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());
                if name == b"Fallback" {
                    fallback_depth = fallback_depth.saturating_sub(1);
                } else if fallback_depth == 0 {
                    match name {
                        b"t" => in_t = false,
                        b"instrText" => in_instr_text = false,
                        b"fldSimple" => {
                            simple_page_depth = simple_page_depth.saturating_sub(1);
                        }
                        b"p" if p_depth > 0 => {
                            p_depth = p_depth.saturating_sub(1);
                            in_t = false;
                            in_instr_text = false;
                            let trimmed = current_para.trim();
                            if !trimmed.is_empty() {
                                paragraphs.push(trimmed.to_string());
                            }
                            current_para.clear();
                            if p_depth == 0 {
                                simple_page_depth = 0;
                                complex_phase = ComplexFieldPhase::None;
                                complex_instr_buf.clear();
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(AppError::malformed_ooxml_with_details(
                    "Malformed XML in word/header*.xml or word/footer*.xml",
                    err.to_string(),
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    let joined = paragraphs.join(" ");
    let mut final_text = joined.trim().to_string();
    if detect_page_field && has_page_numbers {
        if let Some(stripped) = final_text.strip_suffix('|') {
            final_text = stripped.trim().to_string();
        } else if let Some(stripped) = final_text.strip_prefix('|') {
            final_text = stripped.trim().to_string();
        }
    }

    let text_opt = if final_text.is_empty() {
        None
    } else {
        Some(final_text)
    };
    Ok((text_opt, has_page_numbers))
}

fn is_suppressed(
    simple_page_depth: usize,
    complex_phase: ComplexFieldPhase,
    instr_buf: &str,
) -> bool {
    simple_page_depth > 0
        || (complex_phase == ComplexFieldPhase::Result && is_page_instruction(instr_buf))
}

fn update_complex_phase(
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    complex_phase: &mut ComplexFieldPhase,
    complex_instr_buf: &mut String,
    detect_page_field: bool,
    has_page_numbers: &mut bool,
) -> Result<(), AppError> {
    match attr_val(e, reader, b"fldCharType")?.as_deref() {
        Some("begin") => {
            *complex_phase = ComplexFieldPhase::Instr;
            complex_instr_buf.clear();
        }
        Some("separate") => {
            if detect_page_field && is_page_instruction(complex_instr_buf) {
                *has_page_numbers = true;
            }
            *complex_phase = ComplexFieldPhase::Result;
        }
        Some("end") => {
            *complex_phase = ComplexFieldPhase::None;
            complex_instr_buf.clear();
        }
        _ => {}
    }
    Ok(())
}

fn is_page_instruction(instr: &str) -> bool {
    instr
        .split_whitespace()
        .any(|token| token.eq_ignore_ascii_case("PAGE"))
}

fn attr_val(
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    target_local: &[u8],
) -> Result<Option<String>, AppError> {
    for attr_res in e.attributes() {
        let attr = attr_res.map_err(|err| {
            AppError::malformed_ooxml_with_details(
                "Malformed XML attribute in header/footer XML",
                err.to_string(),
            )
        })?;
        if local_name(attr.key.as_ref()) == target_local {
            let val = attr
                .decode_and_unescape_value(reader.decoder())
                .map_err(|err| {
                    AppError::malformed_ooxml_with_details(
                        "Invalid UTF-8 attribute in header/footer XML",
                        err.to_string(),
                    )
                })?
                .into_owned();
            return Ok(Some(val));
        }
    }
    Ok(None)
}

fn local_name(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b':') {
        Some(idx) => &name[idx + 1..],
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_textbox_and_ignores_mc_fallback_and_complex_page_field() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
       xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">
  <w:p>
    <w:r><w:t>Kaghaz Report</w:t></w:r>
    <w:r>
      <mc:AlternateContent>
        <mc:Choice Requires="wps">
          <w:txbxContent>
            <w:p>
              <w:r><w:fldChar w:fldCharType="begin"/></w:r>
              <w:r><w:instrText xml:space="preserve"> PAGE \* MERGEFORMAT </w:instrText></w:r>
              <w:r><w:fldChar w:fldCharType="separate"/></w:r>
              <w:r><w:t>23</w:t></w:r>
              <w:r><w:fldChar w:fldCharType="end"/></w:r>
            </w:p>
          </w:txbxContent>
        </mc:Choice>
        <mc:Fallback>
          <w:txbxContent>
            <w:p><w:r><w:t>Duplicate Fallback Text</w:t></w:r></w:p>
          </w:txbxContent>
        </mc:Fallback>
      </mc:AlternateContent>
    </w:r>
  </w:p>
</w:ftr>"#;

        let (text, has_page) = parse_footer_xml(xml).expect("parses Word textbox footer");
        assert!(has_page);
        assert_eq!(text.as_deref(), Some("Kaghaz Report"));
    }
}
