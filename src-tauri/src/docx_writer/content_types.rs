//! Generates `[Content_Types].xml` for `.docx` OOXML archives.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};
use std::io::Cursor;

use crate::error::AppError;

use super::header_footer_xml::HeaderFooterRegistry;
use super::relationships::MediaRegistry;

pub fn build_content_types_xml(
    include_numbering: bool,
    media: &MediaRegistry,
    headers_footers: &HeaderFooterRegistry,
) -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut types = BytesStart::new("Types");
    types.push_attribute((
        "xmlns",
        "http://schemas.openxmlformats.org/package/2006/content-types",
    ));
    writer.write_event(Event::Start(types)).map_err(xml_err)?;

    write_default(
        &mut writer,
        "rels",
        "application/vnd.openxmlformats-package.relationships+xml",
    )?;
    write_default(&mut writer, "xml", "application/xml")?;
    for (ext, mime) in media.unique_content_types() {
        write_default(&mut writer, ext, mime)?;
    }

    write_override(
        &mut writer,
        "/word/document.xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
    )?;
    write_override(
        &mut writer,
        "/word/styles.xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml",
    )?;
    write_override(
        &mut writer,
        "/docProps/core.xml",
        "application/vnd.openxmlformats-package.core-properties+xml",
    )?;
    write_override(
        &mut writer,
        "/docProps/app.xml",
        "application/vnd.openxmlformats-officedocument.extended-properties+xml",
    )?;

    if include_numbering {
        write_override(
            &mut writer,
            "/word/numbering.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
        )?;
    }

    for hdr in headers_footers.headers() {
        write_override(
            &mut writer,
            &hdr.override_part_name,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml",
        )?;
    }

    for ftr in headers_footers.footers() {
        write_override(
            &mut writer,
            &ftr.override_part_name,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml",
        )?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("Types")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in [Content_Types].xml", e.to_string()))
}

fn write_default(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    ext: &str,
    content_type: &str,
) -> Result<(), AppError> {
    let mut el = BytesStart::new("Default");
    el.push_attribute(("Extension", ext));
    el.push_attribute(("ContentType", content_type));
    writer.write_event(Event::Empty(el)).map_err(xml_err)
}

fn write_override(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    part_name: &str,
    content_type: &str,
) -> Result<(), AppError> {
    let mut el = BytesStart::new("Override");
    el.push_attribute(("PartName", part_name));
    el.push_attribute(("ContentType", content_type));
    writer.write_event(Event::Empty(el)).map_err(xml_err)
}

fn xml_err(err: std::io::Error) -> AppError {
    AppError::internal_with_details("Failed writing [Content_Types].xml", err.to_string())
}
