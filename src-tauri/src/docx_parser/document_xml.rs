//! Streaming `quick-xml` parser for `word/document.xml`.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::HashMap;
use uuid::Uuid;

use crate::document_model::{
    A4_HEIGHT_TWIPS, A4_WIDTH_TWIPS, BlockNode, BorderSpec, BorderStyle, CellBorders, CellPadding,
    HeadingBlock, HyperlinkInline, ImageInline, InlineNode, LEGAL_HEIGHT_TWIPS, LEGAL_WIDTH_TWIPS,
    LETTER_HEIGHT_TWIPS, LETTER_WIDTH_TWIPS, LoadProgressStage, PageNumberFormat, PageOrientation,
    PageSetup, PageSizePreset, ParagraphBlock, ParagraphStyle, Section, TableBlock, TableBorders,
    TableCell, TableProps, TableRow, TextAlignment, TextDirection, TextRun, VerticalAlignment,
};
use crate::error::AppError;

use super::header_footer::{parse_footer_xml, parse_header_xml};
use super::list_grouper::{SectionItem, group_section_items};
use super::numbering::NumberingMap;
use super::relationships::DocumentRelationships;
use super::styles::{
    PartialParagraphProps, PartialRunProps, StyleSheet, normalize_hex_color, parse_alignment,
    parse_ooxml_bool_attr, parse_p_pr_leaf, parse_r_pr_leaf,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VMergeKind {
    Restart,
    Continue,
}

#[derive(Debug, Clone)]
struct ParsedCell {
    cell: TableCell,
    v_merge: Option<VMergeKind>,
}

#[derive(Debug, Clone)]
struct ParsedRow {
    id: String,
    is_header: bool,
    height_twips: Option<u32>,
    cells: Vec<ParsedCell>,
}

#[derive(Debug, Clone)]
struct TableContext {
    id: String,
    props: TableProps,
    rows: Vec<ParsedRow>,
    in_tbl_pr: bool,
    in_tbl_borders: bool,
    active_row: Option<ParsedRow>,
    in_tr_pr: bool,
    active_cell: Option<ParsedCell>,
    in_tc_pr: bool,
    in_tc_borders: bool,
    in_tc_mar: bool,
    cell_items: Vec<SectionItem>,
}

impl TableContext {
    fn new() -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            props: TableProps {
                bidi_visual: false,
                alignment: TextAlignment::Start,
                column_widths_twips: Vec::new(),
                borders: None,
            },
            rows: Vec::new(),
            in_tbl_pr: false,
            in_tbl_borders: false,
            active_row: None,
            in_tr_pr: false,
            active_cell: None,
            in_tc_pr: false,
            in_tc_borders: false,
            in_tc_mar: false,
            cell_items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct ActiveParagraph {
    p_style_id: Option<String>,
    p_pr: PartialParagraphProps,
    num_id: Option<String>,
    ilvl: u32,
    inlines: Vec<InlineNode>,
    in_p_pr: bool,
    in_sect_pr: bool,
    sect_pr_builder: Option<PageSetup>,
}

impl ActiveParagraph {
    fn new() -> Self {
        Self {
            p_style_id: None,
            p_pr: PartialParagraphProps::default(),
            num_id: None,
            ilvl: 0,
            inlines: Vec::new(),
            in_p_pr: false,
            in_sect_pr: false,
            sect_pr_builder: None,
        }
    }
}

#[derive(Debug, Clone)]
struct ActiveHyperlink {
    href: String,
    tooltip: Option<String>,
    runs: Vec<TextRun>,
}

#[derive(Debug, Clone)]
struct ActiveRun {
    r_style_id: Option<String>,
    r_pr: PartialRunProps,
    in_r_pr: bool,
    in_text: bool,
    in_drawing: bool,
    drawing_embed_rid: Option<String>,
    drawing_width_twips: Option<u32>,
    drawing_height_twips: Option<u32>,
    drawing_alt: Option<String>,
    current_text: String,
    events: Vec<RunItem>,
}

impl ActiveRun {
    fn new() -> Self {
        Self {
            r_style_id: None,
            r_pr: PartialRunProps::default(),
            in_r_pr: false,
            in_text: false,
            in_drawing: false,
            drawing_embed_rid: None,
            drawing_width_twips: None,
            drawing_height_twips: None,
            drawing_alt: None,
            current_text: String::new(),
            events: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
enum RunItem {
    Text(String),
    Image(ImageInline),
    HardBreak,
    Tab,
}

/// Parses `word/document.xml` into `Vec<Section>` using resolved styles, numbering, rels, and media.
pub fn parse_document_xml(
    xml: &str,
    styles: &StyleSheet,
    numbering: &NumberingMap,
    relationships: &DocumentRelationships,
    media_parts: &HashMap<String, Vec<u8>>,
    header_footer_parts: &HashMap<String, String>,
) -> Result<Vec<Section>, AppError> {
    parse_document_xml_with_progress(
        xml,
        styles,
        numbering,
        relationships,
        media_parts,
        header_footer_parts,
        |_, _, _| {},
    )
}

/// Parses `word/document.xml` while emitting throttled `parsing_xml` progress (`22%..=70%`).
pub fn parse_document_xml_with_progress<F>(
    xml: &str,
    styles: &StyleSheet,
    numbering: &NumberingMap,
    relationships: &DocumentRelationships,
    media_parts: &HashMap<String, Vec<u8>>,
    header_footer_parts: &HashMap<String, String>,
    on_progress: F,
) -> Result<Vec<Section>, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    let mut inline_media = media_parts.clone();
    parse_document_xml_internal(
        xml,
        styles,
        numbering,
        relationships,
        &mut inline_media,
        None,
        header_footer_parts,
        on_progress,
    )
}

/// Parses `word/document.xml` moving binary media into `protocol_media_out` (`media_id -> (mime, bytes)`)
/// and emitting `kaghaz-media://localhost/<media_id>` URIs instead of inline Base64 strings.
#[allow(clippy::too_many_arguments)]
pub fn parse_document_xml_into_media_store<F>(
    xml: &str,
    styles: &StyleSheet,
    numbering: &NumberingMap,
    relationships: &DocumentRelationships,
    media_parts: &mut HashMap<String, Vec<u8>>,
    protocol_media_out: &mut HashMap<String, (String, Vec<u8>)>,
    header_footer_parts: &HashMap<String, String>,
    on_progress: F,
) -> Result<Vec<Section>, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    parse_document_xml_internal(
        xml,
        styles,
        numbering,
        relationships,
        media_parts,
        Some(protocol_media_out),
        header_footer_parts,
        on_progress,
    )
}

#[allow(clippy::too_many_arguments)]
fn parse_document_xml_internal<F>(
    xml: &str,
    styles: &StyleSheet,
    numbering: &NumberingMap,
    relationships: &DocumentRelationships,
    media_parts: &mut HashMap<String, Vec<u8>>,
    mut protocol_media_out: Option<&mut HashMap<String, (String, Vec<u8>)>>,
    header_footer_parts: &HashMap<String, String>,
    mut on_progress: F,
) -> Result<Vec<Section>, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let total_xml_len = xml.len().max(1);
    let mut xml_element_count: usize = 0;
    let mut last_emitted_pct: u8 = 22;
    let mut assigned_protocol_ids: HashMap<String, (String, String)> = HashMap::new();

    let mut buf = Vec::new();
    let mut xml_stack: Vec<Vec<u8>> = Vec::new();
    let mut saw_root = false;

    let mut sections: Vec<Section> = Vec::new();
    let mut current_section_items: Vec<SectionItem> = Vec::new();
    let mut current_section_setup = PageSetup::default();
    let mut in_body_sect_pr = false;
    let mut in_body = false;

    let mut table_stack: Vec<TableContext> = Vec::new();
    let mut active_para: Option<ActiveParagraph> = None;
    let mut active_hyperlink: Option<ActiveHyperlink> = None;
    let mut active_run: Option<ActiveRun> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                saw_root = true;
                xml_element_count += 1;
                if in_body && xml_element_count.is_multiple_of(500) {
                    let pos = (reader.buffer_position() as usize).min(total_xml_len);
                    let pct = (22 + (pos * 46) / total_xml_len).min(68) as u8;
                    if pct > last_emitted_pct {
                        last_emitted_pct = pct;
                        on_progress(
                            LoadProgressStage::ParsingXml,
                            pct,
                            format!(
                                "Parsing document XML ({} blocks parsed)...",
                                current_section_items.len()
                            ),
                        );
                    }
                }
                xml_stack.push(e.name().as_ref().to_vec());
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());

                if name == b"body" {
                    in_body = true;
                } else if !in_body {
                    // Ignore anything outside w:body
                } else if let Some(run) = active_run.as_mut() {
                    handle_run_child_start(name, &e, &reader, run)?;
                } else if let Some(para) = active_para.as_mut() {
                    if para.in_sect_pr {
                        if let Some(setup) = para.sect_pr_builder.as_mut() {
                            handle_sect_pr_leaf(
                                name,
                                &e,
                                &reader,
                                setup,
                                relationships,
                                header_footer_parts,
                            )?;
                        }
                    } else if para.in_p_pr {
                        match name {
                            b"sectPr" => {
                                para.in_sect_pr = true;
                                para.sect_pr_builder = Some(PageSetup::default());
                            }
                            b"pStyle" => {
                                para.p_style_id = attr_val(&e, &reader, b"val")?;
                            }
                            b"numId" => {
                                para.num_id = attr_val(&e, &reader, b"val")?;
                            }
                            b"ilvl" => {
                                if let Some(v) = attr_val(&e, &reader, b"val")? {
                                    para.ilvl = v.parse::<u32>().unwrap_or(0);
                                }
                            }
                            _ => parse_p_pr_leaf(name, &e, &reader, &mut para.p_pr)?,
                        }
                    } else {
                        match name {
                            b"pPr" => para.in_p_pr = true,
                            b"hyperlink" if active_hyperlink.is_none() => {
                                let r_id = attr_val(&e, &reader, b"id")?;
                                let tooltip = attr_val(&e, &reader, b"tooltip")?;
                                let href = r_id
                                    .as_deref()
                                    .and_then(|id| relationships.hyperlinks.get(id))
                                    .cloned()
                                    .unwrap_or_else(|| "#".to_string());
                                active_hyperlink = Some(ActiveHyperlink {
                                    href,
                                    tooltip,
                                    runs: Vec::new(),
                                });
                            }
                            b"r" => {
                                active_run = Some(ActiveRun::new());
                            }
                            _ => {}
                        }
                    }
                } else if in_body_sect_pr {
                    handle_sect_pr_leaf(
                        name,
                        &e,
                        &reader,
                        &mut current_section_setup,
                        relationships,
                        header_footer_parts,
                    )?;
                } else if name == b"tbl" {
                    table_stack.push(TableContext::new());
                } else if name == b"p" {
                    active_para = Some(ActiveParagraph::new());
                } else if name == b"sectPr" && table_stack.is_empty() {
                    in_body_sect_pr = true;
                    current_section_setup = PageSetup::default();
                } else if let Some(tbl) = table_stack.last_mut() {
                    handle_table_element(name, &e, &reader, tbl)?;
                }
            }
            Ok(Event::Empty(e)) => {
                saw_root = true;
                let raw_name = e.name();
                let name = local_name(raw_name.as_ref());

                if !in_body {
                    // ignore
                } else if let Some(run) = active_run.as_mut() {
                    handle_run_child_empty(name, &e, &reader, run)?;
                } else if let Some(para) = active_para.as_mut() {
                    if para.in_sect_pr {
                        if let Some(setup) = para.sect_pr_builder.as_mut() {
                            handle_sect_pr_leaf(
                                name,
                                &e,
                                &reader,
                                setup,
                                relationships,
                                header_footer_parts,
                            )?;
                        }
                    } else if para.in_p_pr {
                        match name {
                            b"pStyle" => {
                                para.p_style_id = attr_val(&e, &reader, b"val")?;
                            }
                            b"numId" => {
                                para.num_id = attr_val(&e, &reader, b"val")?;
                            }
                            b"ilvl" => {
                                if let Some(v) = attr_val(&e, &reader, b"val")? {
                                    para.ilvl = v.parse::<u32>().unwrap_or(0);
                                }
                            }
                            _ => parse_p_pr_leaf(name, &e, &reader, &mut para.p_pr)?,
                        }
                    } else if name == b"pPr" || name == b"r" {
                        // empty pPr or empty run produces nothing
                    }
                } else if in_body_sect_pr {
                    handle_sect_pr_leaf(
                        name,
                        &e,
                        &reader,
                        &mut current_section_setup,
                        relationships,
                        header_footer_parts,
                    )?;
                } else if name == b"p" {
                    // Self-closing <w:p/>
                    let item = finalize_paragraph(
                        ActiveParagraph::new(),
                        styles,
                        current_section_setup.default_direction,
                    );
                    push_item_to_target(item, &mut table_stack, &mut current_section_items);
                } else if name == b"sectPr" && table_stack.is_empty() {
                    current_section_setup = PageSetup::default();
                } else if let Some(tbl) = table_stack.last_mut() {
                    handle_table_element(name, &e, &reader, tbl)?;
                }
            }
            Ok(Event::Text(e)) => {
                if let Some(run) = active_run.as_mut()
                    && run.in_text {
                        let decoded = e.unescape().map_err(|err| {
                            AppError::malformed_ooxml_with_details(
                                "Failed to decode XML text in word/document.xml",
                                err.to_string(),
                            )
                        })?;
                        run.current_text.push_str(&decoded);
                    }
            }
            Ok(Event::CData(e)) => {
                if let Some(run) = active_run.as_mut()
                    && run.in_text {
                        let decoded = std::str::from_utf8(e.as_ref()).map_err(|err| {
                            AppError::malformed_ooxml_with_details(
                                "Invalid UTF-8 CDATA in word/document.xml",
                                err.to_string(),
                            )
                        })?;
                        run.current_text.push_str(decoded);
                    }
            }
            Ok(Event::End(e)) => {
                let end_raw = e.name().as_ref().to_vec();
                match xml_stack.pop() {
                    Some(open_raw) if open_raw == end_raw => {}
                    Some(open_raw) => {
                        return Err(AppError::malformed_ooxml_with_details(
                            "Mismatched closing XML tag in word/document.xml",
                            format!(
                                "Expected </{}>, found </{}>",
                                String::from_utf8_lossy(&open_raw),
                                String::from_utf8_lossy(&end_raw)
                            ),
                        ));
                    }
                    None => {
                        return Err(AppError::malformed_ooxml_with_details(
                            "Unexpected closing XML tag in word/document.xml",
                            format!("Found </{}> with empty tag stack", String::from_utf8_lossy(&end_raw)),
                        ));
                    }
                }

                let name = local_name(&end_raw);
                if name == b"body" {
                    in_body = false;
                } else if !in_body {
                    // ignore
                } else if let Some(run) = active_run.as_mut() {
                    match name {
                        b"r" => {
                            let finished = active_run.take().ok_or_else(|| {
                                AppError::internal("Missing active_run during </w:r>")
                            })?;
                            let para_dir = active_para
                                .as_ref()
                                .and_then(|p| p.p_pr.direction)
                                .unwrap_or(current_section_setup.default_direction);
                            let p_style_id =
                                active_para.as_ref().and_then(|p| p.p_style_id.clone());
                            let is_rtl_ctx = para_dir == TextDirection::Rtl;
                            finalize_run(
                                finished,
                                p_style_id.as_deref(),
                                styles,
                                is_rtl_ctx,
                                active_hyperlink.as_mut(),
                                active_para.as_mut(),
                            );
                        }
                        b"rPr" => run.in_r_pr = false,
                        b"t" => {
                            run.in_text = false;
                            let text = std::mem::take(&mut run.current_text);
                            run.events.push(RunItem::Text(text));
                        }
                        b"drawing" if run.in_drawing => {
                            run.in_drawing = false;
                            if let Some(rid) = run.drawing_embed_rid.take()
                                && let Some(target_path) = relationships.images.get(&rid)
                            {
                                if let Some(protocol_store) = protocol_media_out.as_deref_mut() {
                                    if let Some((existing_id, existing_mime)) =
                                        assigned_protocol_ids.get(target_path)
                                    {
                                        run.events.push(RunItem::Image(ImageInline {
                                            data_uri: format!(
                                                "kaghaz-media://localhost/{existing_id}"
                                            ),
                                            mime_type: existing_mime.clone(),
                                            width_twips: run.drawing_width_twips.take(),
                                            height_twips: run.drawing_height_twips.take(),
                                            alt: run.drawing_alt.take(),
                                        }));
                                    } else if let Some(bytes) = media_parts.remove(target_path) {
                                        let mime_type = infer_image_mime(target_path, &bytes);
                                        let media_id = Uuid::new_v4().to_string();
                                        protocol_store
                                            .insert(media_id.clone(), (mime_type.clone(), bytes));
                                        assigned_protocol_ids.insert(
                                            target_path.clone(),
                                            (media_id.clone(), mime_type.clone()),
                                        );
                                        run.events.push(RunItem::Image(ImageInline {
                                            data_uri: format!(
                                                "kaghaz-media://localhost/{media_id}"
                                            ),
                                            mime_type,
                                            width_twips: run.drawing_width_twips.take(),
                                            height_twips: run.drawing_height_twips.take(),
                                            alt: run.drawing_alt.take(),
                                        }));
                                    }
                                } else if let Some(bytes) = media_parts.get(target_path) {
                                    let mime_type = infer_image_mime(target_path, bytes);
                                    let encoded = BASE64_STANDARD.encode(bytes);
                                    let data_uri = format!("data:{mime_type};base64,{encoded}");
                                    run.events.push(RunItem::Image(ImageInline {
                                        data_uri,
                                        mime_type,
                                        width_twips: run.drawing_width_twips.take(),
                                        height_twips: run.drawing_height_twips.take(),
                                        alt: run.drawing_alt.take(),
                                    }));
                                }
                            }
                            run.drawing_width_twips = None;
                            run.drawing_height_twips = None;
                            run.drawing_alt = None;
                        }
                        _ => {}
                    }
                } else if name == b"hyperlink" && active_hyperlink.is_some() {
                    if let (Some(link), Some(para)) = (active_hyperlink.take(), active_para.as_mut())
                    {
                        let merged_runs = coalesce_text_runs(link.runs);
                        para.inlines.push(InlineNode::Hyperlink(HyperlinkInline {
                            href: link.href,
                            tooltip: link.tooltip,
                            runs: merged_runs,
                        }));
                    }
                } else if let Some(para) = active_para.as_mut() {
                    match name {
                        b"sectPr" if para.in_sect_pr => {
                            para.in_sect_pr = false;
                        }
                        b"pPr" if para.in_p_pr => {
                            para.in_p_pr = false;
                        }
                        b"p" => {
                            let mut finished = active_para.take().ok_or_else(|| {
                                AppError::internal("Missing active_para during </w:p>")
                            })?;
                            let section_break = finished.sect_pr_builder.take();
                            let is_synthetic_section_break = section_break.is_some()
                                && finished.p_style_id.as_deref() == Some("KaghazSectionBreak")
                                && finished.inlines.is_empty()
                                && table_stack.is_empty();

                            if !is_synthetic_section_break {
                                let item = finalize_paragraph(
                                    finished,
                                    styles,
                                    current_section_setup.default_direction,
                                );
                                push_item_to_target(
                                    item,
                                    &mut table_stack,
                                    &mut current_section_items,
                                );
                            }

                            if let Some(sec_setup) = section_break
                                && table_stack.is_empty() {
                                    let items = std::mem::take(&mut current_section_items);
                                    sections.push(Section {
                                        id: Uuid::new_v4().to_string(),
                                        page_setup: sec_setup,
                                        blocks: group_section_items(items, numbering),
                                    });
                                }
                        }
                        _ => {}
                    }
                } else if in_body_sect_pr && name == b"sectPr" {
                    in_body_sect_pr = false;
                } else if let Some(tbl) = table_stack.last_mut() {
                    match name {
                        b"tblPr" => tbl.in_tbl_pr = false,
                        b"tblBorders" => tbl.in_tbl_borders = false,
                        b"trPr" => tbl.in_tr_pr = false,
                        b"tcPr" => tbl.in_tc_pr = false,
                        b"tcBorders" => tbl.in_tc_borders = false,
                        b"tcMar" => tbl.in_tc_mar = false,
                        b"tc" => {
                            if let Some(mut cell) = tbl.active_cell.take() {
                                let cell_items = std::mem::take(&mut tbl.cell_items);
                                let mut cell_blocks = group_section_items(cell_items, numbering);
                                if cell_blocks.is_empty() {
                                    cell_blocks.push(BlockNode::Paragraph(ParagraphBlock {
                                        id: Uuid::new_v4().to_string(),
                                        style: ParagraphStyle {
                                            direction: current_section_setup.default_direction,
                                            ..ParagraphStyle::default()
                                        },
                                        inlines: Vec::new(),
                                    }));
                                }
                                cell.cell.blocks = cell_blocks;
                                if let Some(row) = tbl.active_row.as_mut() {
                                    row.cells.push(cell);
                                }
                            }
                        }
                        b"tr" => {
                            if let Some(row) = tbl.active_row.take() {
                                tbl.rows.push(row);
                            }
                        }
                        b"tbl" => {
                            if let Some(finished_tbl) = table_stack.pop() {
                                let table_block = finalize_table(finished_tbl);
                                push_item_to_target(
                                    SectionItem::Block(BlockNode::Table(table_block)),
                                    &mut table_stack,
                                    &mut current_section_items,
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(AppError::malformed_ooxml_with_details(
                    "Malformed XML in word/document.xml",
                    err.to_string(),
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    if !saw_root {
        return Err(AppError::malformed_ooxml(
            "word/document.xml contains no XML root element",
        ));
    }

    if !xml_stack.is_empty() {
        let unclosed: Vec<String> = xml_stack
            .iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect();
        return Err(AppError::malformed_ooxml_with_details(
            "Unclosed XML elements in word/document.xml",
            format!("Remaining open tags at EOF: {}", unclosed.join(", ")),
        ));
    }

    // Flush the final (or only) section if it has content or no sections were emitted yet.
    if !current_section_items.is_empty() || sections.is_empty() {
        let blocks = group_section_items(current_section_items, numbering);
        sections.push(Section {
            id: Uuid::new_v4().to_string(),
            page_setup: current_section_setup,
            blocks,
        });
    }

    Ok(sections)
}

fn push_item_to_target(
    item: SectionItem,
    table_stack: &mut [TableContext],
    section_items: &mut Vec<SectionItem>,
) {
    if let Some(tbl) = table_stack.last_mut()
        && tbl.active_cell.is_some() {
            tbl.cell_items.push(item);
            return;
        }
    section_items.push(item);
}

fn handle_run_child_start(
    name: &[u8],
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    run: &mut ActiveRun,
) -> Result<(), AppError> {
    if run.in_r_pr {
        if name == b"rStyle" {
            run.r_style_id = attr_val(e, reader, b"val")?;
        } else {
            parse_r_pr_leaf(name, e, reader, &mut run.r_pr)?;
        }
        return Ok(());
    }

    if run.in_drawing {
        return handle_drawing_leaf(name, e, reader, run);
    }

    match name {
        b"rPr" => run.in_r_pr = true,
        b"t" => {
            run.in_text = true;
            run.current_text.clear();
        }
        b"drawing" => {
            run.in_drawing = true;
            run.drawing_embed_rid = None;
            run.drawing_width_twips = None;
            run.drawing_height_twips = None;
            run.drawing_alt = None;
        }
        b"br" => run.events.push(RunItem::HardBreak),
        b"tab" => run.events.push(RunItem::Tab),
        _ => {}
    }
    Ok(())
}

fn handle_run_child_empty(
    name: &[u8],
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    run: &mut ActiveRun,
) -> Result<(), AppError> {
    if run.in_r_pr {
        if name == b"rStyle" {
            run.r_style_id = attr_val(e, reader, b"val")?;
        } else {
            parse_r_pr_leaf(name, e, reader, &mut run.r_pr)?;
        }
        return Ok(());
    }

    if run.in_drawing {
        return handle_drawing_leaf(name, e, reader, run);
    }

    match name {
        b"br" => run.events.push(RunItem::HardBreak),
        b"tab" => run.events.push(RunItem::Tab),
        b"t" => run.events.push(RunItem::Text(String::new())),
        _ => {}
    }
    Ok(())
}

fn handle_drawing_leaf(
    name: &[u8],
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    run: &mut ActiveRun,
) -> Result<(), AppError> {
    match name {
        b"extent" | b"ext" => {
            if run.drawing_width_twips.is_none()
                && let Some(cx) = attr_val(e, reader, b"cx")?.and_then(|v| v.parse::<u64>().ok())
                && cx > 0
            {
                run.drawing_width_twips = Some(((cx + 317) / 635).max(1) as u32);
            }
            if run.drawing_height_twips.is_none()
                && let Some(cy) = attr_val(e, reader, b"cy")?.and_then(|v| v.parse::<u64>().ok())
                && cy > 0
            {
                run.drawing_height_twips = Some(((cy + 317) / 635).max(1) as u32);
            }
        }
        b"docPr" => {
            if run.drawing_alt.is_none() {
                let alt = attr_val(e, reader, b"descr")?
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        attr_val(e, reader, b"title")
                            .ok()
                            .flatten()
                            .filter(|s| !s.is_empty())
                    });
                run.drawing_alt = alt;
            }
        }
        b"blip" if run.drawing_embed_rid.is_none() => {
            run.drawing_embed_rid = attr_val(e, reader, b"embed")?;
        }
        _ => {}
    }
    Ok(())
}

fn infer_image_mime(path: &str, bytes: &[u8]) -> String {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png".to_string()
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg".to_string()
    } else if lower.ends_with(".webp") {
        "image/webp".to_string()
    } else if lower.ends_with(".gif") {
        "image/gif".to_string()
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png".to_string()
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        "image/jpeg".to_string()
    } else if bytes.starts_with(b"GIF8") {
        "image/gif".to_string()
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp".to_string()
    } else {
        "image/png".to_string()
    }
}

fn finalize_run(
    run: ActiveRun,
    p_style_id: Option<&str>,
    styles: &StyleSheet,
    para_is_rtl: bool,
    mut active_hyperlink: Option<&mut ActiveHyperlink>,
    mut active_para: Option<&mut ActiveParagraph>,
) {
    let mut resolved_r = styles.resolve_paragraph(p_style_id).r_pr;
    let char_r = styles.resolve_character_run(run.r_style_id.as_deref());
    resolved_r.overlay(&char_r);
    resolved_r.overlay(&run.r_pr);

    let has_rtl_script_text = run.events.iter().any(|ev| match ev {
        RunItem::Text(t) => contains_complex_script(t),
        _ => false,
    });
    let has_ltr_script_text = run.events.iter().any(|ev| match ev {
        RunItem::Text(t) => contains_latin_script(t),
        _ => false,
    });

    let is_cs_ctx = match resolved_r.direction {
        Some(TextDirection::Rtl) => true,
        Some(TextDirection::Ltr) => false,
        _ => {
            if has_rtl_script_text {
                true
            } else if has_ltr_script_text {
                false
            } else {
                para_is_rtl
            }
        }
    };
    let style = resolved_r.into_text_run_style(is_cs_ctx);

    for ev in run.events {
        match ev {
            RunItem::Text(text) => {
                if text.is_empty() {
                    continue;
                }
                if let Some(link) = active_hyperlink.as_deref_mut() {
                    link.runs.push(TextRun {
                        text,
                        style: style.clone(),
                    });
                } else if let Some(para) = active_para.as_deref_mut() {
                    push_inline_coalesced(&mut para.inlines, InlineNode::Text(TextRun {
                        text,
                        style: style.clone(),
                    }));
                }
            }
            RunItem::Image(img) => {
                if active_hyperlink.is_none()
                    && let Some(para) = active_para.as_deref_mut()
                {
                    para.inlines.push(InlineNode::Image(img));
                }
            }
            RunItem::HardBreak => {
                if active_hyperlink.is_none()
                    && let Some(para) = active_para.as_deref_mut() {
                        para.inlines.push(InlineNode::HardBreak);
                    }
            }
            RunItem::Tab => {
                if active_hyperlink.is_none()
                    && let Some(para) = active_para.as_deref_mut() {
                        para.inlines.push(InlineNode::Tab);
                    }
            }
        }
    }
}

fn contains_complex_script(text: &str) -> bool {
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

fn contains_latin_script(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x0041..=0x005A
                | 0x0061..=0x007A
                | 0x00C0..=0x024F
                | 0x0370..=0x03FF
                | 0x0400..=0x04FF
                | 0x1E00..=0x1EFF
        )
    })
}

fn push_inline_coalesced(inlines: &mut Vec<InlineNode>, next: InlineNode) {
    if let (Some(InlineNode::Text(prev)), InlineNode::Text(cur)) = (inlines.last_mut(), &next)
        && prev.style == cur.style {
            prev.text.push_str(&cur.text);
            return;
        }
    inlines.push(next);
}

fn coalesce_text_runs(runs: Vec<TextRun>) -> Vec<TextRun> {
    let mut out: Vec<TextRun> = Vec::with_capacity(runs.len());
    for run in runs {
        if let Some(prev) = out.last_mut()
            && prev.style == run.style {
                prev.text.push_str(&run.text);
                continue;
            }
        out.push(run);
    }
    out
}

fn finalize_paragraph(
    para: ActiveParagraph,
    styles: &StyleSheet,
    section_direction: TextDirection,
) -> SectionItem {
    let resolved_style = styles.resolve_paragraph(para.p_style_id.as_deref());
    let mut merged_p_pr = resolved_style.p_pr;
    merged_p_pr.overlay(&para.p_pr);
    let style = merged_p_pr.into_paragraph_style(section_direction);
    let inlines = para.inlines;

    if let Some(num_id) = para.num_id
        && num_id != "0" {
            return SectionItem::ListParagraph {
                num_id,
                ilvl: para.ilvl,
                style,
                inlines,
            };
        }

    if let Some(level) = resolved_style.heading_level
        && (1..=6).contains(&level) {
            return SectionItem::Block(BlockNode::Heading(HeadingBlock {
                id: Uuid::new_v4().to_string(),
                level,
                style,
                inlines,
            }));
        }

    SectionItem::Block(BlockNode::Paragraph(ParagraphBlock {
        id: Uuid::new_v4().to_string(),
        style,
        inlines,
    }))
}

fn handle_sect_pr_leaf(
    name: &[u8],
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    setup: &mut PageSetup,
    relationships: &DocumentRelationships,
    header_footer_parts: &HashMap<String, String>,
) -> Result<(), AppError> {
    match name {
        b"headerReference" => {
            let ref_type = attr_val(e, reader, b"type")?.unwrap_or_else(|| "default".to_string());
            if (ref_type == "default" || setup.header_text.is_none())
                && let Some(rid) = attr_val(e, reader, b"id")?
                && let Some(part_path) = relationships.headers.get(&rid)
                && let Some(xml) = header_footer_parts.get(part_path)
                && let Some(header_text) = parse_header_xml(xml)?
            {
                setup.header_text = Some(header_text);
            }
        }
        b"footerReference" => {
            let ref_type = attr_val(e, reader, b"type")?.unwrap_or_else(|| "default".to_string());
            if (ref_type == "default"
                || (setup.footer_text.is_none() && setup.show_page_numbers.is_none()))
                && let Some(rid) = attr_val(e, reader, b"id")?
                && let Some(part_path) = relationships.footers.get(&rid)
                && let Some(xml) = header_footer_parts.get(part_path)
            {
                let (footer_text, has_page_numbers) = parse_footer_xml(xml)?;
                if let Some(txt) = footer_text {
                    setup.footer_text = Some(txt);
                }
                if has_page_numbers {
                    setup.show_page_numbers = Some(true);
                }
            }
        }
        b"pgNumType" => {
            if let Some(fmt) = attr_val(e, reader, b"fmt")? {
                match fmt.as_str() {
                    "hindiNumbers" | "arabicAlpha" | "arabicAbjad" => {
                        setup.page_number_format = Some(PageNumberFormat::Persian);
                    }
                    "decimal" => {
                        setup.page_number_format = Some(PageNumberFormat::Decimal);
                    }
                    _ => {}
                }
            }
        }
        b"pgSz" => {
            let w = attr_val(e, reader, b"w")?.and_then(|v| v.parse::<u32>().ok());
            let h = attr_val(e, reader, b"h")?.and_then(|v| v.parse::<u32>().ok());
            let orient = attr_val(e, reader, b"orient")?;

            if let (Some(width), Some(height)) = (w, h)
                && width > 0 && height > 0 {
                    setup.width_twips = width;
                    setup.height_twips = height;
                    setup.orientation = if orient.as_deref() == Some("landscape") || width > height
                    {
                        PageOrientation::Landscape
                    } else {
                        PageOrientation::Portrait
                    };
                    setup.preset = detect_page_preset(width, height);
                }
        }
        b"pgMar" => {
            if let Some(v) = attr_val(e, reader, b"top")?.and_then(|s| s.parse::<u32>().ok()) {
                setup.margins.top_twips = v;
            }
            if let Some(v) = attr_val(e, reader, b"right")?.and_then(|s| s.parse::<u32>().ok()) {
                setup.margins.right_twips = v;
            }
            if let Some(v) = attr_val(e, reader, b"bottom")?.and_then(|s| s.parse::<u32>().ok()) {
                setup.margins.bottom_twips = v;
            }
            if let Some(v) = attr_val(e, reader, b"left")?.and_then(|s| s.parse::<u32>().ok()) {
                setup.margins.left_twips = v;
            }
            if let Some(v) = attr_val(e, reader, b"header")?.and_then(|s| s.parse::<u32>().ok()) {
                setup.margins.header_twips = v;
            }
            if let Some(v) = attr_val(e, reader, b"footer")?.and_then(|s| s.parse::<u32>().ok()) {
                setup.margins.footer_twips = v;
            }
        }
        b"bidi" => {
            setup.default_direction = if parse_ooxml_bool_attr(e, reader)? {
                TextDirection::Rtl
            } else {
                TextDirection::Ltr
            };
        }
        _ => {}
    }
    Ok(())
}

fn detect_page_preset(width: u32, height: u32) -> PageSizePreset {
    let (short_edge, long_edge) = if width <= height {
        (width, height)
    } else {
        (height, width)
    };
    let close = |a: u32, b: u32| a.abs_diff(b) <= 20;

    if close(short_edge, A4_WIDTH_TWIPS) && close(long_edge, A4_HEIGHT_TWIPS) {
        PageSizePreset::A4
    } else if close(short_edge, LETTER_WIDTH_TWIPS) && close(long_edge, LETTER_HEIGHT_TWIPS) {
        PageSizePreset::Letter
    } else if close(short_edge, LEGAL_WIDTH_TWIPS) && close(long_edge, LEGAL_HEIGHT_TWIPS) {
        PageSizePreset::Legal
    } else {
        PageSizePreset::Custom
    }
}

fn handle_table_element(
    name: &[u8],
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    tbl: &mut TableContext,
) -> Result<(), AppError> {
    if tbl.in_tc_pr {
        if tbl.in_tc_borders {
            if let Some(spec) = parse_border_spec(e, reader)?
                && let Some(cell) = tbl.active_cell.as_mut() {
                    let borders = cell.cell.borders.get_or_insert_with(CellBorders::default);
                    match name {
                        b"top" => borders.top = Some(spec),
                        b"right" | b"end" => borders.right = Some(spec),
                        b"bottom" => borders.bottom = Some(spec),
                        b"left" | b"start" => borders.left = Some(spec),
                        _ => {}
                    }
                }
            return Ok(());
        }
        if tbl.in_tc_mar {
            if let Some(w) = attr_val(e, reader, b"w")?.and_then(|v| v.parse::<u32>().ok())
                && let Some(cell) = tbl.active_cell.as_mut() {
                    let pad = cell.cell.padding_twips.get_or_insert(CellPadding {
                        top_twips: 0,
                        right_twips: 0,
                        bottom_twips: 0,
                        left_twips: 0,
                    });
                    match name {
                        b"top" => pad.top_twips = w,
                        b"right" | b"end" => pad.right_twips = w,
                        b"bottom" => pad.bottom_twips = w,
                        b"left" | b"start" => pad.left_twips = w,
                        _ => {}
                    }
                }
            return Ok(());
        }
        match name {
            b"tcBorders" => tbl.in_tc_borders = true,
            b"tcMar" => tbl.in_tc_mar = true,
            b"tcW" => {
                if let Some(w) = attr_val(e, reader, b"w")?.and_then(|v| v.parse::<u32>().ok())
                    && let Some(cell) = tbl.active_cell.as_mut() {
                        cell.cell.width_twips = Some(w);
                    }
            }
            b"gridSpan" => {
                if let Some(span) = attr_val(e, reader, b"val")?.and_then(|v| v.parse::<u32>().ok())
                    && let Some(cell) = tbl.active_cell.as_mut() {
                        cell.cell.col_span = span.max(1);
                    }
            }
            b"vMerge" => {
                let kind = match attr_val(e, reader, b"val")?.as_deref() {
                    Some("restart") => VMergeKind::Restart,
                    _ => VMergeKind::Continue,
                };
                if let Some(cell) = tbl.active_cell.as_mut() {
                    cell.v_merge = Some(kind);
                }
            }
            b"vAlign" => {
                if let Some(val) = attr_val(e, reader, b"val")?
                    && let Some(cell) = tbl.active_cell.as_mut() {
                        cell.cell.vertical_align = Some(match val.as_str() {
                            "center" => VerticalAlignment::Center,
                            "bottom" => VerticalAlignment::Bottom,
                            _ => VerticalAlignment::Top,
                        });
                    }
            }
            b"shd" => {
                if let Some(fill) = attr_val(e, reader, b"fill")?
                    && let Some(hex) = normalize_hex_color(&fill)
                        && let Some(cell) = tbl.active_cell.as_mut() {
                            cell.cell.background_color = Some(hex);
                        }
            }
            _ => {}
        }
        return Ok(());
    }

    if tbl.in_tr_pr {
        match name {
            b"tblHeader" => {
                let is_hdr = parse_ooxml_bool_attr(e, reader)?;
                if let Some(row) = tbl.active_row.as_mut() {
                    row.is_header = is_hdr;
                }
            }
            b"trHeight" => {
                if let Some(val) = attr_val(e, reader, b"val")?.and_then(|s| s.parse::<u32>().ok())
                    && let Some(row) = tbl.active_row.as_mut() {
                        row.height_twips = Some(val);
                    }
            }
            _ => {}
        }
        return Ok(());
    }

    if tbl.in_tbl_pr {
        if tbl.in_tbl_borders {
            if let Some(spec) = parse_border_spec(e, reader)? {
                let borders = tbl.props.borders.get_or_insert_with(TableBorders::default);
                match name {
                    b"top" => borders.top = Some(spec),
                    b"right" | b"end" => borders.right = Some(spec),
                    b"bottom" => borders.bottom = Some(spec),
                    b"left" | b"start" => borders.left = Some(spec),
                    b"insideH" => borders.inside_horizontal = Some(spec),
                    b"insideV" => borders.inside_vertical = Some(spec),
                    _ => {}
                }
            }
            return Ok(());
        }
        match name {
            b"bidiVisual" => tbl.props.bidi_visual = parse_ooxml_bool_attr(e, reader)?,
            b"jc" => {
                if let Some(val) = attr_val(e, reader, b"val")?
                    && let Some(align) = parse_alignment(&val) {
                        tbl.props.alignment = align;
                    }
            }
            b"tblBorders" => tbl.in_tbl_borders = true,
            _ => {}
        }
        return Ok(());
    }

    match name {
        b"tblPr" => tbl.in_tbl_pr = true,
        b"gridCol" => {
            if let Some(w) = attr_val(e, reader, b"w")?.and_then(|s| s.parse::<u32>().ok()) {
                tbl.props.column_widths_twips.push(w);
            }
        }
        b"tr" => {
            tbl.active_row = Some(ParsedRow {
                id: Uuid::new_v4().to_string(),
                is_header: false,
                height_twips: None,
                cells: Vec::new(),
            });
        }
        b"trPr" if tbl.active_row.is_some() => tbl.in_tr_pr = true,
        b"tc" if tbl.active_row.is_some() => {
            let row_is_header = tbl.active_row.as_ref().is_some_and(|r| r.is_header);
            tbl.active_cell = Some(ParsedCell {
                cell: TableCell {
                    id: Uuid::new_v4().to_string(),
                    is_header: row_is_header,
                    col_span: 1,
                    row_span: 1,
                    width_twips: None,
                    vertical_align: None,
                    background_color: None,
                    borders: None,
                    padding_twips: None,
                    blocks: Vec::new(),
                },
                v_merge: None,
            });
            tbl.cell_items.clear();
        }
        b"tcPr" if tbl.active_cell.is_some() => tbl.in_tc_pr = true,
        _ => {}
    }

    Ok(())
}

fn finalize_table(tbl: TableContext) -> TableBlock {
    // Collapse vertical merges (`w:vMerge="restart"` + `"continue"`) into `row_span`.
    let mut final_rows: Vec<TableRow> = Vec::with_capacity(tbl.rows.len());
    let mut active_vmerge_owners: HashMap<usize, (usize, usize)> = HashMap::new();

    for parsed_row in tbl.rows {
        let mut cells_out: Vec<TableCell> = Vec::new();
        let mut grid_col: usize = 0;

        for parsed_cell in parsed_row.cells {
            let span = parsed_cell.cell.col_span.max(1) as usize;
            match parsed_cell.v_merge {
                Some(VMergeKind::Continue) => {
                    if let Some(&(owner_r, owner_c)) = active_vmerge_owners.get(&grid_col) {
                        if let Some(row_ref) = final_rows.get_mut(owner_r)
                            && let Some(cell_ref) = row_ref.cells.get_mut(owner_c) {
                                cell_ref.row_span += 1;
                            }
                    } else {
                        // Orphaned continue cell without restart: keep as normal cell so content isn't lost.
                        let mut cell = parsed_cell.cell;
                        cell.is_header = parsed_row.is_header;
                        cells_out.push(cell);
                    }
                }
                Some(VMergeKind::Restart) => {
                    let row_idx = final_rows.len();
                    let cell_idx = cells_out.len();
                    let mut cell = parsed_cell.cell;
                    cell.is_header = parsed_row.is_header;
                    cells_out.push(cell);
                    for c in grid_col..grid_col + span {
                        active_vmerge_owners.insert(c, (row_idx, cell_idx));
                    }
                }
                None => {
                    for c in grid_col..grid_col + span {
                        active_vmerge_owners.remove(&c);
                    }
                    let mut cell = parsed_cell.cell;
                    cell.is_header = parsed_row.is_header;
                    cells_out.push(cell);
                }
            }
            grid_col += span;
        }

        final_rows.push(TableRow {
            id: parsed_row.id,
            is_header: parsed_row.is_header,
            height_twips: parsed_row.height_twips,
            cells: cells_out,
        });
    }

    TableBlock {
        id: tbl.id,
        props: tbl.props,
        rows: final_rows,
    }
}

fn parse_border_spec(
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
) -> Result<Option<BorderSpec>, AppError> {
    let val = attr_val(e, reader, b"val")?;
    let style = match val.as_deref() {
        Some("none") | Some("nil") => BorderStyle::None,
        Some("double") => BorderStyle::Double,
        Some("dashed") => BorderStyle::Dashed,
        Some("dotted") => BorderStyle::Dotted,
        Some(_) => BorderStyle::Single,
        None => return Ok(None),
    };

    let size_eighth_pt = attr_val(e, reader, b"sz")?
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(4);
    let color = attr_val(e, reader, b"color")?
        .as_deref()
        .and_then(normalize_hex_color)
        .unwrap_or_else(|| "#000000".to_string());

    Ok(Some(BorderSpec {
        style,
        size_eighth_pt,
        color,
    }))
}

fn attr_val(
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    target_local: &[u8],
) -> Result<Option<String>, AppError> {
    for attr_res in e.attributes() {
        let attr = attr_res.map_err(|err| {
            AppError::malformed_ooxml_with_details(
                "Malformed XML attribute in word/document.xml",
                err.to_string(),
            )
        })?;
        if local_name(attr.key.as_ref()) == target_local {
            let val = attr
                .decode_and_unescape_value(reader.decoder())
                .map_err(|err| {
                    AppError::malformed_ooxml_with_details(
                        "Invalid UTF-8 attribute in word/document.xml",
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
