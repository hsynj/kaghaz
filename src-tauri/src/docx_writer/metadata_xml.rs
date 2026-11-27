//! Generates `docProps/core.xml` and `docProps/app.xml`.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use std::io::Cursor;

use crate::document_model::DocumentMetadata;
use crate::error::AppError;

/// Emits `docProps/core.xml` from `DocumentMetadata`.
pub fn build_core_props_xml(meta: &DocumentMetadata) -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("cp:coreProperties");
    root.push_attribute((
        "xmlns:cp",
        "http://schemas.openxmlformats.org/package/2006/metadata/core-properties",
    ));
    root.push_attribute(("xmlns:dc", "http://purl.org/dc/elements/1.1/"));
    root.push_attribute(("xmlns:dcterms", "http://purl.org/dc/terms/"));
    root.push_attribute(("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;

    if let Some(title) = &meta.title {
        write_text_elem(&mut writer, "dc:title", title, &[])?;
    }
    if let Some(author) = &meta.author {
        write_text_elem(&mut writer, "dc:creator", author, &[])?;
    }
    if let Some(subject) = &meta.subject {
        write_text_elem(&mut writer, "dc:subject", subject, &[])?;
    }
    if let Some(description) = &meta.description {
        write_text_elem(&mut writer, "dc:description", description, &[])?;
    }
    if let Some(language) = &meta.language {
        write_text_elem(&mut writer, "dc:language", language, &[])?;
    }
    if let Some(created) = &meta.created_at {
        write_text_elem(
            &mut writer,
            "dcterms:created",
            created,
            &[("xsi:type", "dcterms:W3CDTF")],
        )?;
    }
    if let Some(modified) = &meta.modified_at {
        write_text_elem(
            &mut writer,
            "dcterms:modified",
            modified,
            &[("xsi:type", "dcterms:W3CDTF")],
        )?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("cp:coreProperties")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in docProps/core.xml", e.to_string()))
}

/// Emits `docProps/app.xml`.
pub fn build_app_props_xml() -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("Properties");
    root.push_attribute((
        "xmlns",
        "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties",
    ));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;
    write_text_elem(&mut writer, "Application", "Kaghaz", &[])?;
    write_text_elem(&mut writer, "AppVersion", "0.1.0", &[])?;
    writer
        .write_event(Event::End(BytesEnd::new("Properties")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in docProps/app.xml", e.to_string()))
}

fn write_text_elem(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    tag: &str,
    text: &str,
    attrs: &[(&str, &str)],
) -> Result<(), AppError> {
    let mut start = BytesStart::new(tag);
    for &(k, v) in attrs {
        start.push_attribute((k, v));
    }
    writer.write_event(Event::Start(start)).map_err(xml_err)?;
    writer
        .write_event(Event::Text(BytesText::new(text)))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new(tag)))
        .map_err(xml_err)
}

fn xml_err(err: std::io::Error) -> AppError {
    AppError::internal_with_details("Failed writing docProps XML", err.to_string())
}
