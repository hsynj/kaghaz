//! Parser for `word/_rels/document.xml.rels` hyperlink and embedded image relationships.

use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::HashMap;

use crate::error::AppError;

/// Resolved relationships from `word/_rels/document.xml.rels`.
#[derive(Debug, Clone, Default)]
pub struct DocumentRelationships {
    /// Hyperlink `rId -> target URI`.
    pub hyperlinks: HashMap<String, String>,
    /// Embedded image `rId -> normalized archive part path (e.g. "word/media/image1.png")`.
    pub images: HashMap<String, String>,
    /// Header part `rId -> normalized archive part path (e.g. "word/header1.xml")`.
    pub headers: HashMap<String, String>,
    /// Footer part `rId -> normalized archive part path (e.g. "word/footer1.xml")`.
    pub footers: HashMap<String, String>,
}

/// Parses `word/_rels/document.xml.rels` into hyperlink and image maps.
pub fn parse_document_relationships(xml: &str) -> Result<DocumentRelationships, AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut rels = DocumentRelationships::default();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == b"Relationship" {
                    let mut id: Option<String> = None;
                    let mut target: Option<String> = None;
                    let mut rel_type: Option<String> = None;

                    for attr_res in e.attributes() {
                        let attr = attr_res.map_err(|err| {
                            AppError::malformed_ooxml_with_details(
                                "Malformed attribute in word/_rels/document.xml.rels",
                                err.to_string(),
                            )
                        })?;
                        let key = local_name(attr.key.as_ref());
                        let val = attr
                            .decode_and_unescape_value(reader.decoder())
                            .map_err(|err| {
                                AppError::malformed_ooxml_with_details(
                                    "Invalid UTF-8 attribute in word/_rels/document.xml.rels",
                                    err.to_string(),
                                )
                            })?
                            .into_owned();
                        match key {
                            b"Id" => id = Some(val),
                            b"Target" => target = Some(val),
                            b"Type" => rel_type = Some(val),
                            _ => {}
                        }
                    }

                    if let (Some(rel_id), Some(rel_target)) = (id, target) {
                        let ty = rel_type.as_deref().unwrap_or("");
                        if ty.ends_with("/image") || ty.contains("/relationships/image") {
                            rels.images
                                .insert(rel_id, normalize_word_target(&rel_target));
                        } else if ty.ends_with("/header") || ty.contains("/relationships/header") {
                            rels.headers
                                .insert(rel_id, normalize_word_target(&rel_target));
                        } else if ty.ends_with("/footer") || ty.contains("/relationships/footer") {
                            rels.footers
                                .insert(rel_id, normalize_word_target(&rel_target));
                        } else if ty.ends_with("/hyperlink")
                            || ty.contains("hyperlink")
                            || rel_type.is_none()
                        {
                            rels.hyperlinks.insert(rel_id, rel_target);
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(AppError::malformed_ooxml_with_details(
                    "Malformed XML in word/_rels/document.xml.rels",
                    err.to_string(),
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(rels)
}

fn normalize_word_target(target: &str) -> String {
    let trimmed = target.trim().trim_start_matches('/');
    if trimmed.starts_with("word/") {
        trimmed.to_string()
    } else if let Some(rest) = trimmed.strip_prefix("../") {
        rest.to_string()
    } else {
        format!("word/{trimmed}")
    }
}

fn local_name(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b':') {
        Some(idx) => &name[idx + 1..],
        None => name,
    }
}
