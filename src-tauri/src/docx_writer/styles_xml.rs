//! Generates `word/styles.xml` with Latin + Complex Script defaults and Heading1..6.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};
use std::io::Cursor;

use crate::error::AppError;

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Emits a clean, Word/LibreOffice-compatible `word/styles.xml`.
pub fn build_styles_xml() -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("w:styles");
    root.push_attribute(("xmlns:w", W_NS));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;

    // docDefaults
    writer
        .write_event(Event::Start(BytesStart::new("w:docDefaults")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:rPrDefault")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:rPr")))
        .map_err(xml_err)?;
    let mut fonts = BytesStart::new("w:rFonts");
    fonts.push_attribute(("w:ascii", "Inter"));
    fonts.push_attribute(("w:hAnsi", "Inter"));
    fonts.push_attribute(("w:cs", "Vazirmatn"));
    writer.write_event(Event::Empty(fonts)).map_err(xml_err)?;
    write_val_elem(&mut writer, "w:sz", "22")?;
    write_val_elem(&mut writer, "w:szCs", "24")?;
    writer
        .write_event(Event::End(BytesEnd::new("w:rPr")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:rPrDefault")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("w:pPrDefault")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:pPr")))
        .map_err(xml_err)?;
    let mut spacing = BytesStart::new("w:spacing");
    spacing.push_attribute(("w:after", "160"));
    spacing.push_attribute(("w:line", "276"));
    spacing.push_attribute(("w:lineRule", "auto"));
    writer.write_event(Event::Empty(spacing)).map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:pPr")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:pPrDefault")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:docDefaults")))
        .map_err(xml_err)?;

    // Normal style
    let mut normal = BytesStart::new("w:style");
    normal.push_attribute(("w:type", "paragraph"));
    normal.push_attribute(("w:default", "1"));
    normal.push_attribute(("w:styleId", "Normal"));
    writer.write_event(Event::Start(normal)).map_err(xml_err)?;
    write_val_elem(&mut writer, "w:name", "Normal")?;
    writer
        .write_event(Event::Empty(BytesStart::new("w:qFormat")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:style")))
        .map_err(xml_err)?;

    // Heading1 .. Heading6
    for level in 1u8..=6u8 {
        let mut h = BytesStart::new("w:style");
        h.push_attribute(("w:type", "paragraph"));
        let style_id = format!("Heading{level}");
        let name = format!("heading {level}");
        let outline_lvl = (level - 1).to_string();
        h.push_attribute(("w:styleId", style_id.as_str()));
        writer.write_event(Event::Start(h)).map_err(xml_err)?;
        write_val_elem(&mut writer, "w:name", &name)?;
        write_val_elem(&mut writer, "w:basedOn", "Normal")?;
        write_val_elem(&mut writer, "w:next", "Normal")?;
        writer
            .write_event(Event::Start(BytesStart::new("w:pPr")))
            .map_err(xml_err)?;
        write_val_elem(&mut writer, "w:outlineLvl", &outline_lvl)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:pPr")))
            .map_err(xml_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:style")))
            .map_err(xml_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:styles")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in word/styles.xml", e.to_string()))
}

fn write_val_elem(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    tag: &str,
    val: &str,
) -> Result<(), AppError> {
    let mut el = BytesStart::new(tag);
    el.push_attribute(("w:val", val));
    writer.write_event(Event::Empty(el)).map_err(xml_err)
}

fn xml_err(err: std::io::Error) -> AppError {
    AppError::internal_with_details("Failed writing word/styles.xml", err.to_string())
}
