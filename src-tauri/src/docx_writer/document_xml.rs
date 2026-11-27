//! Generates `word/document.xml` with full BiDi, Complex Script, ZWNJ, list, and table support.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use std::collections::HashMap;
use std::io::Cursor;

use crate::document_model::{
    BlockNode, BorderSpec, BorderStyle, HeadingBlock, ImageInline, InlineNode, KaghazDocument,
    LineSpacing, ListBlock, PageNumberFormat, PageOrientation, PageSetup, ParagraphBlock,
    ParagraphStyle, ScriptPosition, TableBlock, TextAlignment, TextDirection, TextRun,
    TextRunStyle, UnderlineStyle, VerticalAlignment, pt_to_half_points,
};
use crate::error::AppError;

use super::header_footer_xml::HeaderFooterRegistry;
use super::numbering_xml::NumberingRegistry;
use super::relationships::{HyperlinkRegistry, MediaRegistry};

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Serializes `KaghazDocument` into `word/document.xml`.
pub fn build_document_xml(
    doc: &KaghazDocument,
    numbering: &NumberingRegistry,
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    headers_footers: &HeaderFooterRegistry,
) -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("w:document");
    root.push_attribute(("xmlns:w", W_NS));
    root.push_attribute(("xmlns:r", R_NS));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("w:body")))
        .map_err(xml_err)?;

    let mut next_doc_pr_id: u32 = 1;
    let last_sec_idx = doc.sections.len().saturating_sub(1);
    for (sec_idx, section) in doc.sections.iter().enumerate() {
        write_blocks(
            &mut writer,
            &section.blocks,
            numbering,
            hyperlinks,
            media,
            &mut next_doc_pr_id,
        )?;

        if sec_idx < last_sec_idx {
            // Paragraph-nested section break for non-final sections
            writer
                .write_event(Event::Start(BytesStart::new("w:p")))
                .map_err(xml_err)?;
            writer
                .write_event(Event::Start(BytesStart::new("w:pPr")))
                .map_err(xml_err)?;
            write_val_elem(&mut writer, "w:pStyle", "KaghazSectionBreak")?;
            write_sect_pr(&mut writer, sec_idx, &section.page_setup, headers_footers)?;
            writer
                .write_event(Event::End(BytesEnd::new("w:pPr")))
                .map_err(xml_err)?;
            writer
                .write_event(Event::End(BytesEnd::new("w:p")))
                .map_err(xml_err)?;
        } else {
            write_sect_pr(&mut writer, sec_idx, &section.page_setup, headers_footers)?;
        }
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:body")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:document")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in word/document.xml", e.to_string()))
}

fn write_blocks(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    blocks: &[BlockNode],
    numbering: &NumberingRegistry,
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    next_doc_pr_id: &mut u32,
) -> Result<(), AppError> {
    for block in blocks {
        match block {
            BlockNode::Paragraph(p) => {
                write_paragraph(writer, p, hyperlinks, media, next_doc_pr_id)?
            }
            BlockNode::Heading(h) => {
                write_heading(writer, h, hyperlinks, media, next_doc_pr_id)?
            }
            BlockNode::List(list) => {
                write_list(writer, list, 0, numbering, hyperlinks, media, next_doc_pr_id)?
            }
            BlockNode::Table(table) => {
                write_table(writer, table, numbering, hyperlinks, media, next_doc_pr_id)?
            }
        }
    }
    Ok(())
}

fn write_paragraph(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    p: &ParagraphBlock,
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    next_doc_pr_id: &mut u32,
) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:p")))
        .map_err(xml_err)?;
    write_p_pr(writer, None, None, &p.style, &p.inlines)?;
    write_inlines(writer, &p.inlines, hyperlinks, media, next_doc_pr_id)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:p")))
        .map_err(xml_err)
}

fn write_heading(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    h: &HeadingBlock,
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    next_doc_pr_id: &mut u32,
) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:p")))
        .map_err(xml_err)?;
    let p_style = format!("Heading{}", h.level);
    write_p_pr(writer, Some(&p_style), None, &h.style, &h.inlines)?;
    write_inlines(writer, &h.inlines, hyperlinks, media, next_doc_pr_id)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:p")))
        .map_err(xml_err)
}

fn write_list(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    list: &ListBlock,
    ilvl: u32,
    numbering: &NumberingRegistry,
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    next_doc_pr_id: &mut u32,
) -> Result<(), AppError> {
    let num_id = numbering
        .num_id_for(&list.id)
        .unwrap_or(&list.list_id);

    for item in &list.items {
        writer
            .write_event(Event::Start(BytesStart::new("w:p")))
            .map_err(xml_err)?;
        write_p_pr(
            writer,
            None,
            Some((num_id, ilvl)),
            &item.paragraph_style,
            &item.inlines,
        )?;
        write_inlines(writer, &item.inlines, hyperlinks, media, next_doc_pr_id)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:p")))
            .map_err(xml_err)?;

        for child in &item.children {
            write_list(
                writer,
                child,
                (ilvl + 1).min(8),
                numbering,
                hyperlinks,
                media,
                next_doc_pr_id,
            )?;
        }
    }
    Ok(())
}

fn write_p_pr(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    p_style: Option<&str>,
    num_pr: Option<(&str, u32)>,
    style: &ParagraphStyle,
    inlines: &[InlineNode],
) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:pPr")))
        .map_err(xml_err)?;

    if let Some(style_id) = p_style {
        write_val_elem(writer, "w:pStyle", style_id)?;
    }

    if let Some((num_id, ilvl)) = num_pr {
        writer
            .write_event(Event::Start(BytesStart::new("w:numPr")))
            .map_err(xml_err)?;
        let ilvl_str = ilvl.to_string();
        write_val_elem(writer, "w:ilvl", &ilvl_str)?;
        write_val_elem(writer, "w:numId", num_id)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:numPr")))
            .map_err(xml_err)?;
    }

    if style.keep_next == Some(true) {
        writer
            .write_event(Event::Empty(BytesStart::new("w:keepNext")))
            .map_err(xml_err)?;
    }
    if style.keep_lines == Some(true) {
        writer
            .write_event(Event::Empty(BytesStart::new("w:keepLines")))
            .map_err(xml_err)?;
    }
    if style.page_break_before == Some(true) {
        writer
            .write_event(Event::Empty(BytesStart::new("w:pageBreakBefore")))
            .map_err(xml_err)?;
    }

    match style.direction {
        TextDirection::Rtl => {
            writer
                .write_event(Event::Empty(BytesStart::new("w:bidi")))
                .map_err(xml_err)?;
        }
        TextDirection::Ltr => {
            write_val_elem(writer, "w:bidi", "0")?;
        }
        TextDirection::Auto => {
            if first_strong_direction_in_inlines(inlines) == Some(TextDirection::Rtl) {
                writer
                    .write_event(Event::Empty(BytesStart::new("w:bidi")))
                    .map_err(xml_err)?;
            }
        }
    }

    let jc = match style.alignment {
        TextAlignment::Start => "start",
        TextAlignment::Center => "center",
        TextAlignment::End => "end",
        TextAlignment::Left => "left",
        TextAlignment::Right => "right",
        TextAlignment::Justify => "both",
    };
    write_val_elem(writer, "w:jc", jc)?;

    // Spacing
    let mut spacing = BytesStart::new("w:spacing");
    let before_s = style.spacing.before_twips.to_string();
    let after_s = style.spacing.after_twips.to_string();
    spacing.push_attribute(("w:before", before_s.as_str()));
    spacing.push_attribute(("w:after", after_s.as_str()));
    let (line_val, line_rule) = match style.spacing.line {
        LineSpacing::Multiple { factor } => (((factor * 240.0).round() as u32).to_string(), "auto"),
        LineSpacing::Exact { twips } => (twips.to_string(), "exact"),
        LineSpacing::AtLeast { twips } => (twips.to_string(), "atLeast"),
    };
    spacing.push_attribute(("w:line", line_val.as_str()));
    spacing.push_attribute(("w:lineRule", line_rule));
    writer.write_event(Event::Empty(spacing)).map_err(xml_err)?;

    // Indentation
    if style.indent.start_twips != 0
        || style.indent.end_twips != 0
        || style.indent.first_line_twips != 0
    {
        let mut ind = BytesStart::new("w:ind");
        let start_s = style.indent.start_twips.to_string();
        let end_s = style.indent.end_twips.to_string();
        ind.push_attribute(("w:start", start_s.as_str()));
        ind.push_attribute(("w:end", end_s.as_str()));
        if style.indent.first_line_twips > 0 {
            let fl = style.indent.first_line_twips.to_string();
            ind.push_attribute(("w:firstLine", fl.as_str()));
            writer.write_event(Event::Empty(ind)).map_err(xml_err)?;
        } else if style.indent.first_line_twips < 0 {
            let hang = (-style.indent.first_line_twips).to_string();
            ind.push_attribute(("w:hanging", hang.as_str()));
            writer.write_event(Event::Empty(ind)).map_err(xml_err)?;
        } else {
            writer.write_event(Event::Empty(ind)).map_err(xml_err)?;
        }
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:pPr")))
        .map_err(xml_err)
}

fn write_inlines(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    inlines: &[InlineNode],
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    next_doc_pr_id: &mut u32,
) -> Result<(), AppError> {
    for inline in inlines {
        match inline {
            InlineNode::Text(run) => write_text_run(writer, run)?,
            InlineNode::Hyperlink(link) => {
                let mut h = BytesStart::new("w:hyperlink");
                if let Some(rid) = hyperlinks.rid_for(&link.href) {
                    h.push_attribute(("r:id", rid));
                }
                if let Some(tooltip) = &link.tooltip {
                    h.push_attribute(("w:tooltip", tooltip.as_str()));
                }
                writer.write_event(Event::Start(h)).map_err(xml_err)?;
                for run in &link.runs {
                    write_text_run(writer, run)?;
                }
                writer
                    .write_event(Event::End(BytesEnd::new("w:hyperlink")))
                    .map_err(xml_err)?;
            }
            InlineNode::Image(img) => {
                write_image_run(writer, img, media, next_doc_pr_id)?;
            }
            InlineNode::HardBreak => {
                writer
                    .write_event(Event::Start(BytesStart::new("w:r")))
                    .map_err(xml_err)?;
                writer
                    .write_event(Event::Empty(BytesStart::new("w:br")))
                    .map_err(xml_err)?;
                writer
                    .write_event(Event::End(BytesEnd::new("w:r")))
                    .map_err(xml_err)?;
            }
            InlineNode::Tab => {
                writer
                    .write_event(Event::Start(BytesStart::new("w:r")))
                    .map_err(xml_err)?;
                writer
                    .write_event(Event::Empty(BytesStart::new("w:tab")))
                    .map_err(xml_err)?;
                writer
                    .write_event(Event::End(BytesEnd::new("w:r")))
                    .map_err(xml_err)?;
            }
        }
    }
    Ok(())
}

fn write_image_run(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    img: &ImageInline,
    media: &MediaRegistry,
    next_doc_pr_id: &mut u32,
) -> Result<(), AppError> {
    let rid = media.rid_for(&img.data_uri).ok_or_else(|| {
        AppError::internal("Missing MediaRegistry entry for ImageInline")
    })?;

    let doc_id = *next_doc_pr_id;
    *next_doc_pr_id = next_doc_pr_id.saturating_add(1);
    let doc_id_s = doc_id.to_string();
    let pic_name = format!("Picture {doc_id}");

    // 1 twip = 635 EMUs exactly
    let cx = (img.width_twips.unwrap_or(3600) as u64).saturating_mul(635).to_string();
    let cy = (img.height_twips.unwrap_or(2700) as u64).saturating_mul(635).to_string();

    writer
        .write_event(Event::Start(BytesStart::new("w:r")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:drawing")))
        .map_err(xml_err)?;

    let mut inline = BytesStart::new("wp:inline");
    inline.push_attribute(("distT", "0"));
    inline.push_attribute(("distB", "0"));
    inline.push_attribute(("distL", "0"));
    inline.push_attribute(("distR", "0"));
    inline.push_attribute((
        "xmlns:wp",
        "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
    ));
    writer.write_event(Event::Start(inline)).map_err(xml_err)?;

    let mut extent = BytesStart::new("wp:extent");
    extent.push_attribute(("cx", cx.as_str()));
    extent.push_attribute(("cy", cy.as_str()));
    writer.write_event(Event::Empty(extent)).map_err(xml_err)?;

    let mut effect = BytesStart::new("wp:effectExtent");
    effect.push_attribute(("l", "0"));
    effect.push_attribute(("t", "0"));
    effect.push_attribute(("r", "0"));
    effect.push_attribute(("b", "0"));
    writer.write_event(Event::Empty(effect)).map_err(xml_err)?;

    let mut doc_pr = BytesStart::new("wp:docPr");
    doc_pr.push_attribute(("id", doc_id_s.as_str()));
    doc_pr.push_attribute(("name", pic_name.as_str()));
    if let Some(alt) = &img.alt {
        doc_pr.push_attribute(("descr", alt.as_str()));
    }
    writer.write_event(Event::Empty(doc_pr)).map_err(xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("wp:cNvGraphicFramePr")))
        .map_err(xml_err)?;
    let mut locks = BytesStart::new("a:graphicFrameLocks");
    locks.push_attribute(("xmlns:a", "http://schemas.openxmlformats.org/drawingml/2006/main"));
    locks.push_attribute(("noChangeAspect", "1"));
    writer.write_event(Event::Empty(locks)).map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("wp:cNvGraphicFramePr")))
        .map_err(xml_err)?;

    let mut graphic = BytesStart::new("a:graphic");
    graphic.push_attribute(("xmlns:a", "http://schemas.openxmlformats.org/drawingml/2006/main"));
    writer.write_event(Event::Start(graphic)).map_err(xml_err)?;

    let mut graphic_data = BytesStart::new("a:graphicData");
    graphic_data.push_attribute((
        "uri",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    ));
    writer
        .write_event(Event::Start(graphic_data))
        .map_err(xml_err)?;

    let mut pic = BytesStart::new("pic:pic");
    pic.push_attribute((
        "xmlns:pic",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    ));
    writer.write_event(Event::Start(pic)).map_err(xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("pic:nvPicPr")))
        .map_err(xml_err)?;
    let mut cnv_pr = BytesStart::new("pic:cNvPr");
    cnv_pr.push_attribute(("id", doc_id_s.as_str()));
    cnv_pr.push_attribute(("name", pic_name.as_str()));
    writer.write_event(Event::Empty(cnv_pr)).map_err(xml_err)?;
    writer
        .write_event(Event::Empty(BytesStart::new("pic:cNvPicPr")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("pic:nvPicPr")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("pic:blipFill")))
        .map_err(xml_err)?;
    let mut blip = BytesStart::new("a:blip");
    blip.push_attribute(("r:embed", rid));
    writer.write_event(Event::Empty(blip)).map_err(xml_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("a:stretch")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::Empty(BytesStart::new("a:fillRect")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:stretch")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("pic:blipFill")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("pic:spPr")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("a:xfrm")))
        .map_err(xml_err)?;
    let mut off = BytesStart::new("a:off");
    off.push_attribute(("x", "0"));
    off.push_attribute(("y", "0"));
    writer.write_event(Event::Empty(off)).map_err(xml_err)?;
    let mut ext = BytesStart::new("a:ext");
    ext.push_attribute(("cx", cx.as_str()));
    ext.push_attribute(("cy", cy.as_str()));
    writer.write_event(Event::Empty(ext)).map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:xfrm")))
        .map_err(xml_err)?;
    let mut prst = BytesStart::new("a:prstGeom");
    prst.push_attribute(("prst", "rect"));
    writer.write_event(Event::Start(prst)).map_err(xml_err)?;
    writer
        .write_event(Event::Empty(BytesStart::new("a:avLst")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:prstGeom")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("pic:spPr")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("pic:pic")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:graphicData")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:graphic")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("wp:inline")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:drawing")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:r")))
        .map_err(xml_err)
}

fn write_text_run(writer: &mut Writer<Cursor<Vec<u8>>>, run: &TextRun) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:r")))
        .map_err(xml_err)?;

    if has_run_style(&run.style) {
        write_r_pr(writer, &run.style)?;
    }

    let mut t = BytesStart::new("w:t");
    if needs_xml_space_preserve(&run.text) {
        t.push_attribute(("xml:space", "preserve"));
    }
    writer.write_event(Event::Start(t)).map_err(xml_err)?;
    writer
        .write_event(Event::Text(BytesText::new(&run.text)))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:t")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("w:r")))
        .map_err(xml_err)
}

fn has_run_style(style: &TextRunStyle) -> bool {
    style.bold.is_some()
        || style.italic.is_some()
        || style.underline.is_some()
        || style.strikethrough.is_some()
        || style.script.is_some()
        || style.color.is_some()
        || style.background_color.is_some()
        || style.font_family.is_some()
        || style.cs_font_family.is_some()
        || style.font_size_pt.is_some()
        || style.direction.is_some()
}

fn write_r_pr(writer: &mut Writer<Cursor<Vec<u8>>>, style: &TextRunStyle) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:rPr")))
        .map_err(xml_err)?;

    if style.font_family.is_some() || style.cs_font_family.is_some() {
        let mut r_fonts = BytesStart::new("w:rFonts");
        let latin = style
            .font_family
            .as_deref()
            .or(style.cs_font_family.as_deref())
            .unwrap_or("Inter");
        let cs = style
            .cs_font_family
            .as_deref()
            .or(style.font_family.as_deref())
            .unwrap_or("Vazirmatn");
        r_fonts.push_attribute(("w:ascii", latin));
        r_fonts.push_attribute(("w:hAnsi", latin));
        r_fonts.push_attribute(("w:cs", cs));
        writer.write_event(Event::Empty(r_fonts)).map_err(xml_err)?;
    }

    if let Some(bold) = style.bold {
        if bold {
            writer
                .write_event(Event::Empty(BytesStart::new("w:b")))
                .map_err(xml_err)?;
            writer
                .write_event(Event::Empty(BytesStart::new("w:bCs")))
                .map_err(xml_err)?;
        } else {
            write_val_elem(writer, "w:b", "0")?;
            write_val_elem(writer, "w:bCs", "0")?;
        }
    }

    if let Some(italic) = style.italic {
        if italic {
            writer
                .write_event(Event::Empty(BytesStart::new("w:i")))
                .map_err(xml_err)?;
            writer
                .write_event(Event::Empty(BytesStart::new("w:iCs")))
                .map_err(xml_err)?;
        } else {
            write_val_elem(writer, "w:i", "0")?;
            write_val_elem(writer, "w:iCs", "0")?;
        }
    }

    if let Some(strike) = style.strikethrough {
        if strike {
            writer
                .write_event(Event::Empty(BytesStart::new("w:strike")))
                .map_err(xml_err)?;
        } else {
            write_val_elem(writer, "w:strike", "0")?;
        }
    }

    if let Some(u) = style.underline {
        let val = match u {
            UnderlineStyle::None => "none",
            UnderlineStyle::Single => "single",
            UnderlineStyle::Double => "double",
            UnderlineStyle::Dotted => "dotted",
            UnderlineStyle::Wave => "wave",
        };
        write_val_elem(writer, "w:u", val)?;
    }

    if let Some(script) = style.script {
        let val = match script {
            ScriptPosition::Normal => "baseline",
            ScriptPosition::Superscript => "superscript",
            ScriptPosition::Subscript => "subscript",
        };
        write_val_elem(writer, "w:vertAlign", val)?;
    }

    if let Some(color) = &style.color {
        let hex = color.trim_start_matches('#');
        write_val_elem(writer, "w:color", hex)?;
    }

    if let Some(bg) = &style.background_color {
        let hex = bg.trim_start_matches('#');
        let mut shd = BytesStart::new("w:shd");
        shd.push_attribute(("w:val", "clear"));
        shd.push_attribute(("w:color", "auto"));
        shd.push_attribute(("w:fill", hex));
        writer.write_event(Event::Empty(shd)).map_err(xml_err)?;
    }

    if let Some(pt) = style.font_size_pt {
        let hp = pt_to_half_points(pt).max(2).to_string();
        write_val_elem(writer, "w:sz", &hp)?;
        write_val_elem(writer, "w:szCs", &hp)?;
    }

    if let Some(dir) = style.direction {
        match dir {
            TextDirection::Rtl => {
                writer
                    .write_event(Event::Empty(BytesStart::new("w:rtl")))
                    .map_err(xml_err)?;
            }
            TextDirection::Ltr => {
                write_val_elem(writer, "w:rtl", "0")?;
            }
            TextDirection::Auto => {}
        }
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:rPr")))
        .map_err(xml_err)
}

fn write_table(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    table: &TableBlock,
    numbering: &NumberingRegistry,
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    next_doc_pr_id: &mut u32,
) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:tbl")))
        .map_err(xml_err)?;

    // <w:tblPr>
    writer
        .write_event(Event::Start(BytesStart::new("w:tblPr")))
        .map_err(xml_err)?;
    if table.props.bidi_visual {
        writer
            .write_event(Event::Empty(BytesStart::new("w:bidiVisual")))
            .map_err(xml_err)?;
    }
    let jc = match table.props.alignment {
        TextAlignment::Start => "start",
        TextAlignment::Center => "center",
        TextAlignment::End => "end",
        TextAlignment::Left => "left",
        TextAlignment::Right => "right",
        TextAlignment::Justify => "start",
    };
    write_val_elem(writer, "w:jc", jc)?;

    if let Some(borders) = &table.props.borders {
        writer
            .write_event(Event::Start(BytesStart::new("w:tblBorders")))
            .map_err(xml_err)?;
        if let Some(b) = &borders.top {
            write_border_elem(writer, "w:top", b)?;
        }
        if let Some(b) = &borders.left {
            write_border_elem(writer, "w:left", b)?;
        }
        if let Some(b) = &borders.bottom {
            write_border_elem(writer, "w:bottom", b)?;
        }
        if let Some(b) = &borders.right {
            write_border_elem(writer, "w:right", b)?;
        }
        if let Some(b) = &borders.inside_horizontal {
            write_border_elem(writer, "w:insideH", b)?;
        }
        if let Some(b) = &borders.inside_vertical {
            write_border_elem(writer, "w:insideV", b)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("w:tblBorders")))
            .map_err(xml_err)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("w:tblPr")))
        .map_err(xml_err)?;

    // <w:tblGrid>
    writer
        .write_event(Event::Start(BytesStart::new("w:tblGrid")))
        .map_err(xml_err)?;
    let grid_widths = if !table.props.column_widths_twips.is_empty() {
        table.props.column_widths_twips.clone()
    } else if let Some(first_row) = table.rows.first() {
        let count: usize = first_row
            .cells
            .iter()
            .map(|c| c.col_span.max(1) as usize)
            .sum();
        vec![2400; count.max(1)]
    } else {
        vec![2400]
    };
    for w in &grid_widths {
        let mut col = BytesStart::new("w:gridCol");
        let w_s = w.to_string();
        col.push_attribute(("w:w", w_s.as_str()));
        writer.write_event(Event::Empty(col)).map_err(xml_err)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("w:tblGrid")))
        .map_err(xml_err)?;

    // Track active vertical merge continuations across rows (`grid_col -> (remaining_rows, span, width)`).
    let mut active_vmerges: HashMap<usize, (u32, u32, Option<u32>)> = HashMap::new();

    for row in &table.rows {
        writer
            .write_event(Event::Start(BytesStart::new("w:tr")))
            .map_err(xml_err)?;

        if row.is_header || row.height_twips.is_some() {
            writer
                .write_event(Event::Start(BytesStart::new("w:trPr")))
                .map_err(xml_err)?;
            if row.is_header {
                writer
                    .write_event(Event::Empty(BytesStart::new("w:tblHeader")))
                    .map_err(xml_err)?;
            }
            if let Some(h) = row.height_twips {
                let mut tr_h = BytesStart::new("w:trHeight");
                let h_s = h.to_string();
                tr_h.push_attribute(("w:val", h_s.as_str()));
                writer.write_event(Event::Empty(tr_h)).map_err(xml_err)?;
            }
            writer
                .write_event(Event::End(BytesEnd::new("w:trPr")))
                .map_err(xml_err)?;
        }

        let mut grid_col: usize = 0;
        let mut cell_iter = row.cells.iter().peekable();

        while cell_iter.peek().is_some() || active_vmerges.contains_key(&grid_col) {
            if let Some((remaining, span, width_twips)) = active_vmerges.remove(&grid_col) {
                write_vmerge_continue_cell(writer, span, width_twips)?;
                if remaining > 1 {
                    active_vmerges.insert(grid_col, (remaining - 1, span, width_twips));
                }
                grid_col += span as usize;
                continue;
            }

            let Some(cell) = cell_iter.next() else {
                break;
            };
            let span = cell.col_span.max(1);
            if cell.row_span > 1 {
                active_vmerges.insert(grid_col, (cell.row_span - 1, span, cell.width_twips));
            }
            write_table_cell(
                writer,
                cell,
                numbering,
                hyperlinks,
                media,
                next_doc_pr_id,
            )?;
            grid_col += span as usize;
        }

        writer
            .write_event(Event::End(BytesEnd::new("w:tr")))
            .map_err(xml_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:tbl")))
        .map_err(xml_err)
}

fn write_table_cell(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    cell: &crate::document_model::TableCell,
    numbering: &NumberingRegistry,
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    next_doc_pr_id: &mut u32,
) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:tc")))
        .map_err(xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("w:tcPr")))
        .map_err(xml_err)?;
    if let Some(w) = cell.width_twips {
        let mut tc_w = BytesStart::new("w:tcW");
        let w_s = w.to_string();
        tc_w.push_attribute(("w:w", w_s.as_str()));
        tc_w.push_attribute(("w:type", "dxa"));
        writer.write_event(Event::Empty(tc_w)).map_err(xml_err)?;
    }
    if cell.col_span > 1 {
        let span_s = cell.col_span.to_string();
        write_val_elem(writer, "w:gridSpan", &span_s)?;
    }
    if cell.row_span > 1 {
        write_val_elem(writer, "w:vMerge", "restart")?;
    }
    if let Some(borders) = &cell.borders {
        writer
            .write_event(Event::Start(BytesStart::new("w:tcBorders")))
            .map_err(xml_err)?;
        if let Some(b) = &borders.top {
            write_border_elem(writer, "w:top", b)?;
        }
        if let Some(b) = &borders.left {
            write_border_elem(writer, "w:left", b)?;
        }
        if let Some(b) = &borders.bottom {
            write_border_elem(writer, "w:bottom", b)?;
        }
        if let Some(b) = &borders.right {
            write_border_elem(writer, "w:right", b)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("w:tcBorders")))
            .map_err(xml_err)?;
    }
    if let Some(bg) = &cell.background_color {
        let mut shd = BytesStart::new("w:shd");
        shd.push_attribute(("w:val", "clear"));
        shd.push_attribute(("w:color", "auto"));
        shd.push_attribute(("w:fill", bg.trim_start_matches('#')));
        writer.write_event(Event::Empty(shd)).map_err(xml_err)?;
    }
    if let Some(pad) = &cell.padding_twips {
        writer
            .write_event(Event::Start(BytesStart::new("w:tcMar")))
            .map_err(xml_err)?;
        write_mar_elem(writer, "w:top", pad.top_twips)?;
        write_mar_elem(writer, "w:left", pad.left_twips)?;
        write_mar_elem(writer, "w:bottom", pad.bottom_twips)?;
        write_mar_elem(writer, "w:right", pad.right_twips)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:tcMar")))
            .map_err(xml_err)?;
    }
    if let Some(va) = cell.vertical_align {
        let val = match va {
            VerticalAlignment::Top => "top",
            VerticalAlignment::Center => "center",
            VerticalAlignment::Bottom => "bottom",
        };
        write_val_elem(writer, "w:vAlign", val)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("w:tcPr")))
        .map_err(xml_err)?;

    write_blocks(
        writer,
        &cell.blocks,
        numbering,
        hyperlinks,
        media,
        next_doc_pr_id,
    )?;

    // ECMA-376 §17.4.66: <w:tc> must end with a <w:p> if its last block is a nested table.
    if matches!(cell.blocks.last(), Some(BlockNode::Table(_))) || cell.blocks.is_empty() {
        writer
            .write_event(Event::Empty(BytesStart::new("w:p")))
            .map_err(xml_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:tc")))
        .map_err(xml_err)
}

fn write_vmerge_continue_cell(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    col_span: u32,
    width_twips: Option<u32>,
) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:tc")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:tcPr")))
        .map_err(xml_err)?;
    if let Some(w) = width_twips {
        let mut tc_w = BytesStart::new("w:tcW");
        let w_s = w.to_string();
        tc_w.push_attribute(("w:w", w_s.as_str()));
        tc_w.push_attribute(("w:type", "dxa"));
        writer.write_event(Event::Empty(tc_w)).map_err(xml_err)?;
    }
    if col_span > 1 {
        let span_s = col_span.to_string();
        write_val_elem(writer, "w:gridSpan", &span_s)?;
    }
    write_val_elem(writer, "w:vMerge", "continue")?;
    writer
        .write_event(Event::End(BytesEnd::new("w:tcPr")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::Empty(BytesStart::new("w:p")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:tc")))
        .map_err(xml_err)
}

fn write_border_elem(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    tag: &str,
    spec: &BorderSpec,
) -> Result<(), AppError> {
    let mut el = BytesStart::new(tag);
    let style = match spec.style {
        BorderStyle::None => "none",
        BorderStyle::Single => "single",
        BorderStyle::Double => "double",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
    };
    let sz_s = spec.size_eighth_pt.to_string();
    el.push_attribute(("w:val", style));
    el.push_attribute(("w:sz", sz_s.as_str()));
    el.push_attribute(("w:space", "0"));
    el.push_attribute(("w:color", spec.color.trim_start_matches('#')));
    writer.write_event(Event::Empty(el)).map_err(xml_err)
}

fn write_mar_elem(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    tag: &str,
    twips: u32,
) -> Result<(), AppError> {
    let mut el = BytesStart::new(tag);
    let w_s = twips.to_string();
    el.push_attribute(("w:w", w_s.as_str()));
    el.push_attribute(("w:type", "dxa"));
    writer.write_event(Event::Empty(el)).map_err(xml_err)
}

fn write_sect_pr(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    sec_idx: usize,
    setup: &PageSetup,
    headers_footers: &HeaderFooterRegistry,
) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new("w:sectPr")))
        .map_err(xml_err)?;

    if let Some(hdr_rid) = headers_footers.header_rid_for_section(sec_idx) {
        let mut hdr_ref = BytesStart::new("w:headerReference");
        hdr_ref.push_attribute(("w:type", "default"));
        hdr_ref.push_attribute(("r:id", hdr_rid));
        writer.write_event(Event::Empty(hdr_ref)).map_err(xml_err)?;
    }

    if let Some(ftr_rid) = headers_footers.footer_rid_for_section(sec_idx) {
        let mut ftr_ref = BytesStart::new("w:footerReference");
        ftr_ref.push_attribute(("w:type", "default"));
        ftr_ref.push_attribute(("r:id", ftr_rid));
        writer.write_event(Event::Empty(ftr_ref)).map_err(xml_err)?;
    }

    let mut pg_sz = BytesStart::new("w:pgSz");
    let w_s = setup.width_twips.to_string();
    let h_s = setup.height_twips.to_string();
    pg_sz.push_attribute(("w:w", w_s.as_str()));
    pg_sz.push_attribute(("w:h", h_s.as_str()));
    if setup.orientation == PageOrientation::Landscape {
        pg_sz.push_attribute(("w:orient", "landscape"));
    }
    writer.write_event(Event::Empty(pg_sz)).map_err(xml_err)?;

    let mut pg_mar = BytesStart::new("w:pgMar");
    let top_s = setup.margins.top_twips.to_string();
    let right_s = setup.margins.right_twips.to_string();
    let bottom_s = setup.margins.bottom_twips.to_string();
    let left_s = setup.margins.left_twips.to_string();
    let header_s = setup.margins.header_twips.to_string();
    let footer_s = setup.margins.footer_twips.to_string();
    pg_mar.push_attribute(("w:top", top_s.as_str()));
    pg_mar.push_attribute(("w:right", right_s.as_str()));
    pg_mar.push_attribute(("w:bottom", bottom_s.as_str()));
    pg_mar.push_attribute(("w:left", left_s.as_str()));
    pg_mar.push_attribute(("w:header", header_s.as_str()));
    pg_mar.push_attribute(("w:footer", footer_s.as_str()));
    writer.write_event(Event::Empty(pg_mar)).map_err(xml_err)?;

    if let Some(fmt) = setup.page_number_format {
        let mut pg_num = BytesStart::new("w:pgNumType");
        pg_num.push_attribute((
            "w:fmt",
            match fmt {
                PageNumberFormat::Persian => "hindiNumbers",
                PageNumberFormat::Decimal => "decimal",
            },
        ));
        writer.write_event(Event::Empty(pg_num)).map_err(xml_err)?;
    }

    match setup.default_direction {
        TextDirection::Rtl => {
            writer
                .write_event(Event::Empty(BytesStart::new("w:bidi")))
                .map_err(xml_err)?;
        }
        TextDirection::Ltr => {
            write_val_elem(writer, "w:bidi", "0")?;
        }
        TextDirection::Auto => {}
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:sectPr")))
        .map_err(xml_err)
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

fn needs_xml_space_preserve(text: &str) -> bool {
    text.starts_with(char::is_whitespace)
        || text.ends_with(char::is_whitespace)
        || text.contains("  ")
        || text.contains('\t')
        || text.contains('\n')
}

/// UAX #9 first-strong character detector across inline nodes.
pub fn first_strong_direction_in_inlines(inlines: &[InlineNode]) -> Option<TextDirection> {
    for inline in inlines {
        match inline {
            InlineNode::Text(run) => {
                if let Some(dir) = first_strong_char_direction(&run.text) {
                    return Some(dir);
                }
            }
            InlineNode::Hyperlink(link) => {
                for run in &link.runs {
                    if let Some(dir) = first_strong_char_direction(&run.text) {
                        return Some(dir);
                    }
                }
            }
            InlineNode::Image(_) | InlineNode::HardBreak | InlineNode::Tab => {}
        }
    }
    None
}

fn first_strong_char_direction(text: &str) -> Option<TextDirection> {
    for ch in text.chars() {
        let code = ch as u32;
        if matches!(
            code,
            0x0590..=0x05FF
                | 0x0600..=0x06FF
                | 0x0750..=0x077F
                | 0x08A0..=0x08FF
                | 0xFB50..=0xFDFF
                | 0xFE70..=0xFEFF
                | 0x200F
        ) {
            return Some(TextDirection::Rtl);
        }
        if code == 0x200E
            || matches!(
                code,
                0x0041..=0x005A
                    | 0x0061..=0x007A
                    | 0x00C0..=0x024F
                    | 0x0370..=0x03FF
                    | 0x0400..=0x04FF
                    | 0x1E00..=0x1EFF
            )
        {
            return Some(TextDirection::Ltr);
        }
    }
    None
}

fn xml_err(err: std::io::Error) -> AppError {
    AppError::internal_with_details("Failed writing word/document.xml", err.to_string())
}
