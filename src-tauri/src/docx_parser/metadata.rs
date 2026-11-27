//! Parser for `docProps/core.xml` document metadata.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::document_model::DocumentMetadata;
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoreField {
    Title,
    Author,
    Subject,
    Description,
    Language,
    CreatedAt,
    ModifiedAt,
}

/// Parses `docProps/core.xml` into `DocumentMetadata`.
pub fn parse_core_metadata(xml: &str) -> Result<DocumentMetadata, AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut metadata = DocumentMetadata::default();
    let mut active_field: Option<CoreField> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                active_field = match local_name(e.name().as_ref()) {
                    b"title" => Some(CoreField::Title),
                    b"creator" => Some(CoreField::Author),
                    b"subject" => Some(CoreField::Subject),
                    b"description" => Some(CoreField::Description),
                    b"language" => Some(CoreField::Language),
                    b"created" => Some(CoreField::CreatedAt),
                    b"modified" => Some(CoreField::ModifiedAt),
                    _ => None,
                };
            }
            Ok(Event::Text(e)) => {
                if let Some(field) = active_field {
                    let value = match e.unescape() {
                        Ok(text) => text.into_owned(),
                        Err(_) => String::from_utf8_lossy(e.as_ref()).into_owned(),
                    };
                    if !value.is_empty() {
                        match field {
                            CoreField::Title => metadata.title = Some(value),
                            CoreField::Author => metadata.author = Some(value),
                            CoreField::Subject => metadata.subject = Some(value),
                            CoreField::Description => metadata.description = Some(value),
                            CoreField::Language => metadata.language = Some(value),
                            CoreField::CreatedAt => metadata.created_at = Some(value),
                            CoreField::ModifiedAt => metadata.modified_at = Some(value),
                        }
                    }
                }
            }
            Ok(Event::End(_)) => {
                active_field = None;
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(AppError::malformed_ooxml_with_details(
                    "Malformed XML in docProps/core.xml",
                    err.to_string(),
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(metadata)
}

fn local_name(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b':') {
        Some(idx) => &name[idx + 1..],
        None => name,
    }
}
