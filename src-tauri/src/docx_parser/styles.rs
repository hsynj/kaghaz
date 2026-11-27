//! Parser and inheritance resolver for `word/styles.xml`.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::{HashMap, HashSet};

use crate::document_model::{
    LineSpacing, ParagraphIndent, ParagraphSpacing, ParagraphStyle, ScriptPosition, TextAlignment,
    TextDirection, TextRunStyle, UnderlineStyle, half_points_to_pt,
};
use crate::error::AppError;

/// Partial paragraph properties collected from XML (`<w:pPr>`).
#[derive(Debug, Clone, Default)]
pub struct PartialParagraphProps {
    pub direction: Option<TextDirection>,
    pub alignment: Option<TextAlignment>,
    pub before_twips: Option<u32>,
    pub after_twips: Option<u32>,
    pub line: Option<LineSpacing>,
    pub start_twips: Option<i32>,
    pub end_twips: Option<i32>,
    pub first_line_twips: Option<i32>,
    pub keep_next: Option<bool>,
    pub keep_lines: Option<bool>,
    pub page_break_before: Option<bool>,
}

impl PartialParagraphProps {
    pub fn overlay(&mut self, child: &Self) {
        if child.direction.is_some() {
            self.direction = child.direction;
        }
        if child.alignment.is_some() {
            self.alignment = child.alignment;
        }
        if child.before_twips.is_some() {
            self.before_twips = child.before_twips;
        }
        if child.after_twips.is_some() {
            self.after_twips = child.after_twips;
        }
        if child.line.is_some() {
            self.line = child.line;
        }
        if child.start_twips.is_some() {
            self.start_twips = child.start_twips;
        }
        if child.end_twips.is_some() {
            self.end_twips = child.end_twips;
        }
        if child.first_line_twips.is_some() {
            self.first_line_twips = child.first_line_twips;
        }
        if child.keep_next.is_some() {
            self.keep_next = child.keep_next;
        }
        if child.keep_lines.is_some() {
            self.keep_lines = child.keep_lines;
        }
        if child.page_break_before.is_some() {
            self.page_break_before = child.page_break_before;
        }
    }

    pub fn into_paragraph_style(self, section_direction: TextDirection) -> ParagraphStyle {
        let defaults = ParagraphStyle::default();
        ParagraphStyle {
            direction: self.direction.unwrap_or(section_direction),
            alignment: self.alignment.unwrap_or(defaults.alignment),
            spacing: ParagraphSpacing {
                before_twips: self.before_twips.unwrap_or(defaults.spacing.before_twips),
                after_twips: self.after_twips.unwrap_or(defaults.spacing.after_twips),
                line: self.line.unwrap_or(defaults.spacing.line),
            },
            indent: ParagraphIndent {
                start_twips: self.start_twips.unwrap_or(defaults.indent.start_twips),
                end_twips: self.end_twips.unwrap_or(defaults.indent.end_twips),
                first_line_twips: self
                    .first_line_twips
                    .unwrap_or(defaults.indent.first_line_twips),
            },
            keep_next: self.keep_next,
            keep_lines: self.keep_lines,
            page_break_before: self.page_break_before,
        }
    }
}

/// Partial run properties collected from XML (`<w:rPr>`).
#[derive(Debug, Clone, Default)]
pub struct PartialRunProps {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<UnderlineStyle>,
    pub strikethrough: Option<bool>,
    pub script: Option<ScriptPosition>,
    pub color: Option<String>,
    pub background_color: Option<String>,
    pub font_family: Option<String>,
    pub cs_font_family: Option<String>,
    pub sz_half_pt: Option<u32>,
    pub sz_cs_half_pt: Option<u32>,
    pub direction: Option<TextDirection>,
}

impl PartialRunProps {
    pub fn overlay(&mut self, child: &Self) {
        if child.bold.is_some() {
            self.bold = child.bold;
        }
        if child.italic.is_some() {
            self.italic = child.italic;
        }
        if child.underline.is_some() {
            self.underline = child.underline;
        }
        if child.strikethrough.is_some() {
            self.strikethrough = child.strikethrough;
        }
        if child.script.is_some() {
            self.script = child.script;
        }
        if child.color.is_some() {
            self.color = child.color.clone();
        }
        if child.background_color.is_some() {
            self.background_color = child.background_color.clone();
        }
        if child.font_family.is_some() {
            self.font_family = child.font_family.clone();
        }
        if child.cs_font_family.is_some() {
            self.cs_font_family = child.cs_font_family.clone();
        }
        if child.sz_half_pt.is_some() {
            self.sz_half_pt = child.sz_half_pt;
        }
        if child.sz_cs_half_pt.is_some() {
            self.sz_cs_half_pt = child.sz_cs_half_pt;
        }
        if child.direction.is_some() {
            self.direction = child.direction;
        }
    }

    pub fn into_text_run_style(self, is_rtl_context: bool) -> TextRunStyle {
        let effective_half_pt = if is_rtl_context {
            self.sz_cs_half_pt.or(self.sz_half_pt)
        } else {
            self.sz_half_pt.or(self.sz_cs_half_pt)
        };

        TextRunStyle {
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            strikethrough: self.strikethrough,
            script: self.script,
            color: self.color,
            background_color: self.background_color,
            font_family: self.font_family,
            cs_font_family: self.cs_font_family,
            font_size_pt: effective_half_pt.map(half_points_to_pt),
            direction: self.direction,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct StyleDef {
    style_id: String,
    style_type: String,
    name: Option<String>,
    based_on: Option<String>,
    outline_lvl: Option<u8>,
    p_pr: PartialParagraphProps,
    r_pr: PartialRunProps,
}

/// Resolved paragraph-level style metadata including detected heading level.
#[derive(Debug, Clone, Default)]
pub struct ResolvedParagraphStyle {
    pub heading_level: Option<u8>,
    pub p_pr: PartialParagraphProps,
    pub r_pr: PartialRunProps,
}

/// Parsed `word/styles.xml` style sheet.
#[derive(Debug, Clone, Default)]
pub struct StyleSheet {
    doc_default_p_pr: PartialParagraphProps,
    styles: HashMap<String, StyleDef>,
}

impl StyleSheet {
    /// Resolves paragraph properties, optional heading level (`1..=6`), and style run defaults.
    pub fn resolve_paragraph(&self, style_id: Option<&str>) -> ResolvedParagraphStyle {
        let mut out_p = self.doc_default_p_pr.clone();
        let mut out_r = PartialRunProps::default();
        let mut heading_level: Option<u8> = None;

        if let Some(id) = style_id {
            let chain = self.collect_chain(id);
            for def in chain {
                out_p.overlay(&def.p_pr);
                // Only apply explicit non-Normal style run formatting (e.g., Title, Heading1..6)
                // so unstyled Normal runs don't absorb implicit docDefaults.
                if def.style_id != "Normal" {
                    out_r.overlay(&def.r_pr);
                }
                if let Some(lvl) = def.outline_lvl
                    && lvl <= 5 {
                        heading_level = Some(lvl + 1);
                    }
                if heading_level.is_none() {
                    heading_level = detect_canonical_heading(&def.style_id)
                        .or_else(|| def.name.as_deref().and_then(detect_canonical_heading));
                }
            }
            if heading_level.is_none() {
                heading_level = detect_canonical_heading(id);
            }
        }

        ResolvedParagraphStyle {
            heading_level,
            p_pr: out_p,
            r_pr: out_r,
        }
    }

    /// Resolves a character style (`<w:rStyle w:val="..."/>`) chain.
    pub fn resolve_character_run(&self, style_id: Option<&str>) -> PartialRunProps {
        let mut out = PartialRunProps::default();
        if let Some(id) = style_id {
            for def in self.collect_chain(id) {
                if def.style_type == "character" {
                    out.overlay(&def.r_pr);
                }
            }
        }
        out
    }

    fn collect_chain(&self, start_id: &str) -> Vec<&StyleDef> {
        let mut chain = Vec::new();
        let mut visited = HashSet::new();
        let mut cursor = Some(start_id.to_string());

        while let Some(id) = cursor {
            if !visited.insert(id.clone()) || chain.len() >= 32 {
                break;
            }
            if let Some(def) = self.styles.get(&id) {
                chain.push(def);
                cursor = def.based_on.clone();
            } else {
                break;
            }
        }

        chain.reverse();
        chain
    }
}

/// Parses `word/styles.xml` into a `StyleSheet`.
pub fn parse_styles(xml: &str) -> Result<StyleSheet, AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut sheet = StyleSheet::default();
    let mut buf = Vec::new();

    let mut in_doc_defaults = false;
    let mut in_p_pr_default = false;
    let mut active_style: Option<StyleDef> = None;
    let mut in_p_pr = false;
    let mut in_r_pr = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());
                match name {
                    b"docDefaults" => in_doc_defaults = true,
                    b"pPrDefault" if in_doc_defaults => in_p_pr_default = true,
                    b"style" => {
                        let style_id = attr_val(&e, &reader, b"styleId")?.unwrap_or_default();
                        let style_type = attr_val(&e, &reader, b"type")?.unwrap_or_default();
                        active_style = Some(StyleDef {
                            style_id,
                            style_type,
                            ..StyleDef::default()
                        });
                    }
                    b"pPr" if in_p_pr_default || active_style.is_some() => in_p_pr = true,
                    b"rPr" if active_style.is_some() => in_r_pr = true,
                    _ => handle_style_leaf(
                        name,
                        &e,
                        &reader,
                        in_p_pr_default,
                        in_p_pr,
                        in_r_pr,
                        &mut sheet,
                        active_style.as_mut(),
                    )?,
                }
            }
            Ok(Event::Empty(e)) => {
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());
                handle_style_leaf(
                    name,
                    &e,
                    &reader,
                    in_p_pr_default,
                    in_p_pr,
                    in_r_pr,
                    &mut sheet,
                    active_style.as_mut(),
                )?;
            }
            Ok(Event::End(e)) => {
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());
                match name {
                    b"docDefaults" => {
                        in_doc_defaults = false;
                        in_p_pr_default = false;
                        in_p_pr = false;
                    }
                    b"pPrDefault" => {
                        in_p_pr_default = false;
                        in_p_pr = false;
                    }
                    b"pPr" => in_p_pr = false,
                    b"rPr" => in_r_pr = false,
                    b"style" => {
                        if let Some(def) = active_style.take()
                            && !def.style_id.is_empty() {
                                sheet.styles.insert(def.style_id.clone(), def);
                            }
                        in_p_pr = false;
                        in_r_pr = false;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(AppError::malformed_ooxml_with_details(
                    "Malformed XML in word/styles.xml",
                    err.to_string(),
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(sheet)
}

#[allow(clippy::too_many_arguments)]
fn handle_style_leaf(
    name: &[u8],
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    in_p_pr_default: bool,
    in_p_pr: bool,
    in_r_pr: bool,
    sheet: &mut StyleSheet,
    active_style: Option<&mut StyleDef>,
) -> Result<(), AppError> {
    if in_p_pr_default && in_p_pr {
        parse_p_pr_leaf(name, e, reader, &mut sheet.doc_default_p_pr)?;
        return Ok(());
    }

    let Some(style) = active_style else {
        return Ok(());
    };

    if in_p_pr {
        if name == b"outlineLvl" {
            if let Some(val) = attr_val(e, reader, b"val")? {
                style.outline_lvl = val.parse::<u8>().ok();
            }
        } else {
            parse_p_pr_leaf(name, e, reader, &mut style.p_pr)?;
        }
    } else if in_r_pr {
        parse_r_pr_leaf(name, e, reader, &mut style.r_pr)?;
    } else {
        match name {
            b"name" => style.name = attr_val(e, reader, b"val")?,
            b"basedOn" => style.based_on = attr_val(e, reader, b"val")?,
            _ => {}
        }
    }

    Ok(())
}

/// Parses a single `<w:pPr>` child element into `PartialParagraphProps`.
pub fn parse_p_pr_leaf(
    name: &[u8],
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    props: &mut PartialParagraphProps,
) -> Result<(), AppError> {
    match name {
        b"bidi" => {
            let enabled = parse_ooxml_bool_attr(e, reader)?;
            props.direction = Some(if enabled {
                TextDirection::Rtl
            } else {
                TextDirection::Ltr
            });
        }
        b"jc" => {
            if let Some(val) = attr_val(e, reader, b"val")? {
                props.alignment = parse_alignment(&val);
            }
        }
        b"spacing" => {
            if let Some(v) = attr_val(e, reader, b"before")? {
                props.before_twips = v.parse::<u32>().ok();
            }
            if let Some(v) = attr_val(e, reader, b"after")? {
                props.after_twips = v.parse::<u32>().ok();
            }
            if let Some(line_str) = attr_val(e, reader, b"line")?
                && let Ok(line_val) = line_str.parse::<u32>()
                    && line_val > 0 {
                        let rule = attr_val(e, reader, b"lineRule")?;
                        props.line = Some(match rule.as_deref() {
                            Some("exact") => LineSpacing::Exact { twips: line_val },
                            Some("atLeast") => LineSpacing::AtLeast { twips: line_val },
                            _ => LineSpacing::Multiple {
                                factor: (line_val as f32) / 240.0,
                            },
                        });
                    }
        }
        b"ind" => {
            if let Some(v) = attr_val(e, reader, b"start")?.or(attr_val(e, reader, b"left")?) {
                props.start_twips = v.parse::<i32>().ok();
            }
            if let Some(v) = attr_val(e, reader, b"end")?.or(attr_val(e, reader, b"right")?) {
                props.end_twips = v.parse::<i32>().ok();
            }
            if let Some(v) = attr_val(e, reader, b"firstLine")? {
                props.first_line_twips = v.parse::<i32>().ok();
            } else if let Some(v) = attr_val(e, reader, b"hanging")?
                && let Ok(h) = v.parse::<i32>() {
                    props.first_line_twips = Some(-h);
                }
        }
        b"keepNext" => {
            props.keep_next = Some(parse_ooxml_bool_attr(e, reader)?);
        }
        b"keepLines" => {
            props.keep_lines = Some(parse_ooxml_bool_attr(e, reader)?);
        }
        b"pageBreakBefore" => {
            props.page_break_before = Some(parse_ooxml_bool_attr(e, reader)?);
        }
        _ => {}
    }
    Ok(())
}

/// Parses a single `<w:rPr>` child element into `PartialRunProps`.
pub fn parse_r_pr_leaf(
    name: &[u8],
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    props: &mut PartialRunProps,
) -> Result<(), AppError> {
    match name {
        b"b" | b"bCs" => {
            let val = parse_ooxml_bool_attr(e, reader)?;
            if name == b"b" || props.bold.is_none() {
                props.bold = Some(val);
            }
        }
        b"i" | b"iCs" => {
            let val = parse_ooxml_bool_attr(e, reader)?;
            if name == b"i" || props.italic.is_none() {
                props.italic = Some(val);
            }
        }
        b"u" => {
            if let Some(val) = attr_val(e, reader, b"val")? {
                props.underline = Some(match val.as_str() {
                    "none" => UnderlineStyle::None,
                    "double" => UnderlineStyle::Double,
                    "dotted" => UnderlineStyle::Dotted,
                    "wave" => UnderlineStyle::Wave,
                    _ => UnderlineStyle::Single,
                });
            } else {
                props.underline = Some(UnderlineStyle::Single);
            }
        }
        b"strike" | b"dstrike" => {
            props.strikethrough = Some(parse_ooxml_bool_attr(e, reader)?);
        }
        b"vertAlign" => {
            if let Some(val) = attr_val(e, reader, b"val")? {
                props.script = Some(match val.as_str() {
                    "superscript" => ScriptPosition::Superscript,
                    "subscript" => ScriptPosition::Subscript,
                    _ => ScriptPosition::Normal,
                });
            }
        }
        b"color" => {
            if let Some(val) = attr_val(e, reader, b"val")?
                && let Some(hex) = normalize_hex_color(&val) {
                    props.color = Some(hex);
                }
        }
        b"shd" => {
            if let Some(fill) = attr_val(e, reader, b"fill")?
                && let Some(hex) = normalize_hex_color(&fill) {
                    props.background_color = Some(hex);
                }
        }
        b"highlight" => {
            if props.background_color.is_none()
                && let Some(val) = attr_val(e, reader, b"val")?
                    && let Some(hex) = map_highlight_name_to_hex(&val) {
                        props.background_color = Some(hex.to_string());
                    }
        }
        b"rFonts" => {
            if let Some(ascii) =
                attr_val(e, reader, b"ascii")?.or(attr_val(e, reader, b"hAnsi")?)
            {
                props.font_family = Some(ascii);
            }
            if let Some(cs) = attr_val(e, reader, b"cs")? {
                props.cs_font_family = Some(cs);
            }
        }
        b"sz" => {
            if let Some(val) = attr_val(e, reader, b"val")?
                && let Ok(hp) = val.parse::<u32>()
                    && hp > 0 {
                        props.sz_half_pt = Some(hp);
                    }
        }
        b"szCs" => {
            if let Some(val) = attr_val(e, reader, b"val")?
                && let Ok(hp) = val.parse::<u32>()
                    && hp > 0 {
                        props.sz_cs_half_pt = Some(hp);
                    }
        }
        b"rtl" => {
            let enabled = parse_ooxml_bool_attr(e, reader)?;
            props.direction = Some(if enabled {
                TextDirection::Rtl
            } else {
                TextDirection::Ltr
            });
        }
        _ => {}
    }
    Ok(())
}

/// Parses an OOXML boolean toggle element (`<w:b/>` -> true, `<w:b w:val="0"/>` -> false).
pub fn parse_ooxml_bool_attr(
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
) -> Result<bool, AppError> {
    match attr_val(e, reader, b"val")?.as_deref() {
        Some("0") | Some("false") | Some("off") => Ok(false),
        _ => Ok(true),
    }
}

/// Normalizes a 6-digit hex color string into uppercase `#RRGGBB`, returning `None` for `"auto"` or invalid values.
pub fn normalize_hex_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.eq_ignore_ascii_case("auto") {
        return None;
    }
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(format!("#{}", trimmed.to_ascii_uppercase()))
    } else {
        None
    }
}

/// Maps OOXML `w:jc` values to `TextAlignment`.
pub fn parse_alignment(val: &str) -> Option<TextAlignment> {
    match val {
        "start" => Some(TextAlignment::Start),
        "center" => Some(TextAlignment::Center),
        "end" => Some(TextAlignment::End),
        "left" => Some(TextAlignment::Left),
        "right" => Some(TextAlignment::Right),
        "both" | "distribute" => Some(TextAlignment::Justify),
        _ => None,
    }
}

fn map_highlight_name_to_hex(name: &str) -> Option<&'static str> {
    match name {
        "yellow" => Some("#FFFF00"),
        "green" => Some("#00FF00"),
        "cyan" => Some("#00FFFF"),
        "magenta" => Some("#FF00FF"),
        "blue" => Some("#0000FF"),
        "red" => Some("#FF0000"),
        "darkBlue" => Some("#000080"),
        "darkCyan" => Some("#008080"),
        "darkGreen" => Some("#008000"),
        "darkMagenta" => Some("#800080"),
        "darkRed" => Some("#800000"),
        "darkYellow" => Some("#808000"),
        "darkGray" => Some("#808080"),
        "lightGray" => Some("#C0C0C0"),
        "black" => Some("#000000"),
        "white" => Some("#FFFFFF"),
        _ => None,
    }
}

fn detect_canonical_heading(val: &str) -> Option<u8> {
    match val.to_ascii_lowercase().as_str() {
        "heading1" | "heading 1" => Some(1),
        "heading2" | "heading 2" => Some(2),
        "heading3" | "heading 3" => Some(3),
        "heading4" | "heading 4" => Some(4),
        "heading5" | "heading 5" => Some(5),
        "heading6" | "heading 6" => Some(6),
        _ => None,
    }
}

fn attr_val(
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    target_local: &[u8],
) -> Result<Option<String>, AppError> {
    for attr_res in e.attributes() {
        let attr = attr_res.map_err(|err| {
            AppError::malformed_ooxml_with_details(
                "Malformed XML attribute in word/styles.xml",
                err.to_string(),
            )
        })?;
        if local_name(attr.key.as_ref()) == target_local {
            let val = attr
                .decode_and_unescape_value(reader.decoder())
                .map_err(|err| {
                    AppError::malformed_ooxml_with_details(
                        "Invalid UTF-8 attribute in word/styles.xml",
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
