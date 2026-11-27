//! Parser for `word/numbering.xml` (abstractNum + num -> ListKind / ListNumberFormat).

use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::HashMap;

use crate::document_model::{ListKind, ListNumberFormat};
use crate::error::AppError;

/// Resolved numbering definition for a single `(numId, ilvl)` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedListLevel {
    pub kind: ListKind,
    pub number_format: Option<ListNumberFormat>,
    pub start_index: Option<u32>,
}

#[derive(Debug, Clone, Default)]
struct AbstractLevelDef {
    kind: Option<ListKind>,
    number_format: Option<ListNumberFormat>,
    start_index: Option<u32>,
}

#[derive(Debug, Clone, Default)]
struct NumInstanceDef {
    abstract_num_id: Option<String>,
    start_overrides: HashMap<u32, u32>,
}

/// Lookup table resolving OOXML `w:numId` and `w:ilvl` into AST list properties.
#[derive(Debug, Clone, Default)]
pub struct NumberingMap {
    abstract_nums: HashMap<String, HashMap<u32, AbstractLevelDef>>,
    nums: HashMap<String, NumInstanceDef>,
}

impl NumberingMap {
    /// Resolves `(num_id, ilvl)` to `ResolvedListLevel`, falling back gracefully to decimal ordered list.
    pub fn resolve(&self, num_id: &str, ilvl: u32) -> ResolvedListLevel {
        if let Some(num_def) = self.nums.get(num_id)
            && let Some(abs_id) = &num_def.abstract_num_id
                && let Some(levels) = self.abstract_nums.get(abs_id)
                    && let Some(lvl_def) = levels.get(&ilvl) {
                        let kind = lvl_def.kind.unwrap_or(ListKind::Ordered);
                        let number_format = match kind {
                            ListKind::Bullet => None,
                            ListKind::Ordered => {
                                Some(lvl_def.number_format.unwrap_or(ListNumberFormat::Decimal))
                            }
                        };
                        let start_index = match kind {
                            ListKind::Bullet => None,
                            ListKind::Ordered => {
                                num_def.start_overrides.get(&ilvl).copied().or(lvl_def.start_index)
                            }
                        };
                        return ResolvedListLevel {
                            kind,
                            number_format,
                            start_index,
                        };
                    }

        ResolvedListLevel {
            kind: ListKind::Ordered,
            number_format: Some(ListNumberFormat::Decimal),
            start_index: Some(1),
        }
    }
}

/// Parses `word/numbering.xml` into a `NumberingMap`.
pub fn parse_numbering(xml: &str) -> Result<NumberingMap, AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut map = NumberingMap::default();
    let mut buf = Vec::new();

    let mut active_abstract_id: Option<String> = None;
    let mut active_abstract_levels: HashMap<u32, AbstractLevelDef> = HashMap::new();
    let mut active_ilvl: Option<u32> = None;
    let mut active_lvl_def = AbstractLevelDef::default();

    let mut active_num_id: Option<String> = None;
    let mut active_num_def = NumInstanceDef::default();
    let mut active_override_ilvl: Option<u32> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());
                match name {
                    b"abstractNum" => {
                        active_abstract_id = attr_val(&e, &reader, b"abstractNumId")?;
                        active_abstract_levels.clear();
                    }
                    b"lvl" if active_abstract_id.is_some() => {
                        active_ilvl = attr_val(&e, &reader, b"ilvl")?
                            .and_then(|v| v.parse::<u32>().ok());
                        active_lvl_def = AbstractLevelDef::default();
                    }
                    b"num" => {
                        active_num_id = attr_val(&e, &reader, b"numId")?;
                        active_num_def = NumInstanceDef::default();
                    }
                    b"lvlOverride" if active_num_id.is_some() => {
                        active_override_ilvl = attr_val(&e, &reader, b"ilvl")?
                            .and_then(|v| v.parse::<u32>().ok());
                    }
                    b"start" if active_ilvl.is_some() => {
                        if let Some(val) = attr_val(&e, &reader, b"val")? {
                            active_lvl_def.start_index = val.parse::<u32>().ok();
                        }
                    }
                    b"numFmt" if active_ilvl.is_some() => {
                        if let Some(val) = attr_val(&e, &reader, b"val")? {
                            let (kind, fmt) = map_num_fmt(&val);
                            active_lvl_def.kind = Some(kind);
                            active_lvl_def.number_format = fmt;
                        }
                    }
                    b"abstractNumId" if active_num_id.is_some() => {
                        active_num_def.abstract_num_id = attr_val(&e, &reader, b"val")?;
                    }
                    b"startOverride" if active_override_ilvl.is_some() => {
                        if let (Some(ilvl), Some(val)) =
                            (active_override_ilvl, attr_val(&e, &reader, b"val")?)
                            && let Ok(parsed) = val.parse::<u32>() {
                                active_num_def.start_overrides.insert(ilvl, parsed);
                            }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());
                match name {
                    b"start" if active_ilvl.is_some() => {
                        if let Some(val) = attr_val(&e, &reader, b"val")? {
                            active_lvl_def.start_index = val.parse::<u32>().ok();
                        }
                    }
                    b"numFmt" if active_ilvl.is_some() => {
                        if let Some(val) = attr_val(&e, &reader, b"val")? {
                            let (kind, fmt) = map_num_fmt(&val);
                            active_lvl_def.kind = Some(kind);
                            active_lvl_def.number_format = fmt;
                        }
                    }
                    b"abstractNumId" if active_num_id.is_some() => {
                        active_num_def.abstract_num_id = attr_val(&e, &reader, b"val")?;
                    }
                    b"startOverride" if active_override_ilvl.is_some() => {
                        if let (Some(ilvl), Some(val)) =
                            (active_override_ilvl, attr_val(&e, &reader, b"val")?)
                            && let Ok(parsed) = val.parse::<u32>() {
                                active_num_def.start_overrides.insert(ilvl, parsed);
                            }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());
                match name {
                    b"lvl" => {
                        if let Some(ilvl) = active_ilvl.take() {
                            active_abstract_levels.insert(ilvl, active_lvl_def.clone());
                        }
                    }
                    b"abstractNum" => {
                        if let Some(abs_id) = active_abstract_id.take() {
                            map.abstract_nums
                                .insert(abs_id, std::mem::take(&mut active_abstract_levels));
                        }
                    }
                    b"lvlOverride" => {
                        active_override_ilvl = None;
                    }
                    b"num" => {
                        if let Some(num_id) = active_num_id.take() {
                            map.nums
                                .insert(num_id, std::mem::take(&mut active_num_def));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(AppError::malformed_ooxml_with_details(
                    "Malformed XML in word/numbering.xml",
                    err.to_string(),
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(map)
}

fn map_num_fmt(raw: &str) -> (ListKind, Option<ListNumberFormat>) {
    match raw {
        "bullet" => (ListKind::Bullet, None),
        "hindiNumbers" | "arabicAlpha" | "arabicAbjad" | "persian" => {
            (ListKind::Ordered, Some(ListNumberFormat::Persian))
        }
        "lowerLetter" => (ListKind::Ordered, Some(ListNumberFormat::LowerLetter)),
        "upperLetter" => (ListKind::Ordered, Some(ListNumberFormat::UpperLetter)),
        "lowerRoman" => (ListKind::Ordered, Some(ListNumberFormat::LowerRoman)),
        "upperRoman" => (ListKind::Ordered, Some(ListNumberFormat::UpperRoman)),
        _ => (ListKind::Ordered, Some(ListNumberFormat::Decimal)),
    }
}

fn attr_val(
    e: &quick_xml::events::BytesStart<'_>,
    reader: &Reader<&[u8]>,
    target_local: &[u8],
) -> Result<Option<String>, AppError> {
    for attr_res in e.attributes() {
        let attr = attr_res.map_err(|err| {
            AppError::malformed_ooxml_with_details(
                "Malformed XML attribute in word/numbering.xml",
                err.to_string(),
            )
        })?;
        if local_name(attr.key.as_ref()) == target_local {
            let val = attr
                .decode_and_unescape_value(reader.decoder())
                .map_err(|err| {
                    AppError::malformed_ooxml_with_details(
                        "Invalid UTF-8 attribute in word/numbering.xml",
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
