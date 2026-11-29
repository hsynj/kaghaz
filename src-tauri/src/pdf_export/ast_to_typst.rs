//! Pure AST-to-Typst 0.15 markup serializer for `KaghazDocument`.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::document_model::{
    BlockNode, BorderSpec, BorderStyle, HeadingBlock, HyperlinkInline, ImageInline, InlineNode,
    KaghazDocument, LineSpacing, ListBlock, ListItem, ListKind, ListNumberFormat, PageNumberFormat,
    ParagraphBlock, ParagraphStyle, ScriptPosition, Section, TableBlock, TableBorders, TableCell,
    TextAlignment, TextDirection, TextRun, UnderlineStyle, VerticalAlignment,
    extract_kaghaz_media_id, twips_to_pt, validate_document,
};
use crate::error::AppError;

const RTL_FONT_STACK: [&str; 8] = [
    "Vazirmatn",
    "Inter",
    "Noto Sans Arabic",
    "Noto Naskh Arabic",
    "Tahoma",
    "Segoe UI",
    "DejaVu Sans",
    "Libertinus Serif",
];

const LTR_FONT_STACK: [&str; 8] = [
    "Inter",
    "Vazirmatn",
    "Noto Sans Arabic",
    "Noto Naskh Arabic",
    "Tahoma",
    "Segoe UI",
    "DejaVu Sans",
    "Libertinus Serif",
];

const DEFAULT_TABLE_STROKE: &str = "0.5pt + rgb(\"#94A3B8\")";
const DEFAULT_HEADER_CELL_FILL: &str = "#F8FAFC";
const CHROME_TEXT_COLOR: &str = "#64748B";

/// Reference to a media asset referenced by generated Typst markup via a virtual `/media/...` path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualMediaRef {
    /// Virtual path starting with `/media/`, e.g. `"/media/media-1.png"` or `"/media/inline-1.png"`.
    pub virtual_path: String,
    /// Original `ImageInline.data_uri` (`kaghaz-media://localhost/<id>` or `data:image/...;base64,...`).
    pub source_uri: String,
    /// Normalized lowercase MIME type (e.g. `"image/png"`).
    pub mime_type: String,
}

/// Result of serializing a `KaghazDocument` to Typst 0.15 markup and deduplicated media references.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypstRenderBundle {
    pub markup: String,
    pub media_refs: Vec<VirtualMediaRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResolvedDir {
    Ltr,
    Rtl,
}

impl ResolvedDir {
    fn typst_dir(self) -> &'static str {
        match self {
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
        }
    }

    fn typst_lang(self) -> &'static str {
        match self {
            Self::Ltr => "en",
            Self::Rtl => "fa",
        }
    }

    fn base_font_stack(self) -> &'static [&'static str] {
        match self {
            Self::Ltr => &LTR_FONT_STACK,
            Self::Rtl => &RTL_FONT_STACK,
        }
    }
}

struct MediaRegistry {
    uri_to_path: HashMap<String, String>,
    refs: Vec<VirtualMediaRef>,
    next_index: usize,
}

impl MediaRegistry {
    fn new() -> Self {
        Self {
            uri_to_path: HashMap::new(),
            refs: Vec::new(),
            next_index: 1,
        }
    }

    fn register(&mut self, img: &ImageInline) -> String {
        if let Some(existing) = self.uri_to_path.get(&img.data_uri) {
            return existing.clone();
        }

        let mime_type = img.mime_type.trim().to_ascii_lowercase();
        let ext = mime_to_extension(&mime_type);
        let idx = self.next_index;
        self.next_index += 1;

        let virtual_path = if let Some(media_id) = extract_kaghaz_media_id(&img.data_uri) {
            let sanitized = sanitize_media_id(media_id);
            format!("/media/{sanitized}-{idx}.{ext}")
        } else {
            format!("/media/inline-{idx}.{ext}")
        };

        self.uri_to_path
            .insert(img.data_uri.clone(), virtual_path.clone());
        self.refs.push(VirtualMediaRef {
            virtual_path: virtual_path.clone(),
            source_uri: img.data_uri.clone(),
            mime_type,
        });

        virtual_path
    }
}

/// Validates and serializes a `KaghazDocument` into Typst 0.15 markup and virtual media references.
pub fn serialize_document_to_typst(doc: &KaghazDocument) -> Result<TypstRenderBundle, AppError> {
    validate_document(doc)?;

    let mut out = String::new();
    let mut media = MediaRegistry::new();

    emit_document_metadata(doc, &mut out);

    let doc_fallback_dir = resolve_doc_default_dir(doc);
    for (sec_idx, section) in doc.sections.iter().enumerate() {
        if sec_idx > 0 {
            out.push_str("#pagebreak(weak: true)\n\n");
        }
        serialize_section(section, doc_fallback_dir, &mut media, &mut out);
    }

    Ok(TypstRenderBundle {
        markup: out,
        media_refs: media.refs,
    })
}

/// Validates and serializes a `KaghazDocument` directly into Typst 0.15 markup.
pub fn document_to_typst_markup(doc: &KaghazDocument) -> Result<String, AppError> {
    serialize_document_to_typst(doc).map(|bundle| bundle.markup)
}

/// Escapes plain text for safe inclusion in Typst markup mode while preserving UTF-8 and BiDi characters.
pub fn escape_typst_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\r' => {}
            '\n' => out.push_str(" \\ \n"),
            '\\' | '#' | '$' | '*' | '_' | '`' | '<' | '>' | '@' | '[' | ']' | '~' | '=' | '-'
            | '+' | '/' | ':' | '"' | '\'' => {
                out.push('\\');
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out
}

/// Escapes a string literal for safe inclusion inside Typst `"..."` double quotes.
pub fn escape_typst_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn emit_document_metadata(doc: &KaghazDocument, out: &mut String) {
    let title = doc
        .metadata
        .title
        .as_deref()
        .filter(|s| !s.trim().is_empty());
    let author = doc
        .metadata
        .author
        .as_deref()
        .filter(|s| !s.trim().is_empty());

    let mut args = Vec::new();
    if let Some(t) = title {
        args.push(format!("title: \"{}\"", escape_typst_string(t)));
    }
    if let Some(a) = author {
        args.push(format!("author: \"{}\"", escape_typst_string(a)));
    }

    if !args.is_empty() {
        let _ = writeln!(out, "#set document({})", args.join(", "));
    }
}

fn serialize_section(
    section: &Section,
    doc_fallback_dir: ResolvedDir,
    media: &mut MediaRegistry,
    out: &mut String,
) {
    let section_dir = resolve_section_dir(section, doc_fallback_dir);
    let ps = &section.page_setup;
    let margins = &ps.margins;

    let header_expr = match ps.header_text.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(text) => format!(
            "[#set text(dir: {}, size: 9pt, fill: rgb(\"{CHROME_TEXT_COLOR}\")); {}]",
            section_dir.typst_dir(),
            escape_typst_text(text)
        ),
        None => "none".to_string(),
    };

    let footer_text = ps.footer_text.as_deref().filter(|s| !s.trim().is_empty());
    let show_page_numbers = ps.show_page_numbers == Some(true);
    let footer_expr = if footer_text.is_some() || show_page_numbers {
        let pattern = match ps.page_number_format {
            Some(PageNumberFormat::Persian) => "۱",
            Some(PageNumberFormat::Decimal) => "1",
            None if section_dir == ResolvedDir::Rtl => "۱",
            None => "1",
        };
        let left_cell = match footer_text {
            Some(text) => format!("[{}]", escape_typst_text(text)),
            None => "[]".to_string(),
        };
        let right_cell = if show_page_numbers {
            format!("[#context counter(page).display(\"{pattern}\")]")
        } else {
            "[]".to_string()
        };
        format!(
            "[#set text(dir: {}, size: 9pt, fill: rgb(\"{CHROME_TEXT_COLOR}\")); #grid(columns: (1fr, auto), align: (start, end), {left_cell}, {right_cell})]",
            section_dir.typst_dir()
        )
    } else {
        "none".to_string()
    };

    let _ = writeln!(
        out,
        "#set page(width: {}, height: {}, margin: (top: {}, right: {}, bottom: {}, left: {}), header-ascent: {}, footer-descent: {}, header: {}, footer: {})",
        twips_u32_to_pt_str(ps.width_twips),
        twips_u32_to_pt_str(ps.height_twips),
        twips_u32_to_pt_str(margins.top_twips),
        twips_u32_to_pt_str(margins.right_twips),
        twips_u32_to_pt_str(margins.bottom_twips),
        twips_u32_to_pt_str(margins.left_twips),
        twips_u32_to_pt_str(margins.header_twips),
        twips_u32_to_pt_str(margins.footer_twips),
        header_expr,
        footer_expr,
    );

    let font_tuple = format_font_tuple(section_dir, None, None);
    let _ = writeln!(
        out,
        "#set text(font: {font_tuple}, fallback: true, size: 11pt, lang: \"{}\", dir: {})",
        section_dir.typst_lang(),
        section_dir.typst_dir(),
    );

    for block in &section.blocks {
        serialize_block(block, section_dir, media, out);
    }
}

fn serialize_block(
    block: &BlockNode,
    parent_dir: ResolvedDir,
    media: &mut MediaRegistry,
    out: &mut String,
) {
    match block {
        BlockNode::Paragraph(p) => serialize_paragraph(p, parent_dir, media, out),
        BlockNode::Heading(h) => serialize_heading(h, parent_dir, media, out),
        BlockNode::List(list) => serialize_list(list, parent_dir, media, out),
        BlockNode::Table(table) => serialize_table(table, media, out),
    }
}

fn serialize_paragraph(
    para: &ParagraphBlock,
    parent_dir: ResolvedDir,
    media: &mut MediaRegistry,
    out: &mut String,
) {
    if para.style.page_break_before == Some(true) {
        out.push_str("#pagebreak(weak: true)\n");
    }

    let dir = resolve_inlines_dir(para.style.direction, &para.inlines, parent_dir);
    let body = if para.inlines.is_empty() {
        "#par[\u{00A0}]".to_string()
    } else {
        let mut content = String::new();
        serialize_inlines(&para.inlines, dir, media, &mut content);
        format!("#par[{content}]")
    };

    emit_styled_paragraph_block(&para.style, dir, &body, None, out);
}

fn serialize_heading(
    heading: &HeadingBlock,
    parent_dir: ResolvedDir,
    media: &mut MediaRegistry,
    out: &mut String,
) {
    if heading.style.page_break_before == Some(true) {
        out.push_str("#pagebreak(weak: true)\n");
    }

    let dir = resolve_inlines_dir(heading.style.direction, &heading.inlines, parent_dir);
    let heading_size = heading_default_size_pt(heading.level);

    let mut content = String::new();
    if heading.inlines.is_empty() {
        content.push('\u{00A0}');
    } else {
        serialize_inlines(&heading.inlines, dir, media, &mut content);
    }

    let heading_rules = format!(
        "#show heading: set block(above: 0pt, below: 0pt)\n  #show heading: set text(size: {heading_size}, weight: \"bold\")\n"
    );
    let body = format!("#heading(level: {})[{content}]", heading.level);

    emit_styled_paragraph_block(&heading.style, dir, &body, Some(&heading_rules), out);
}

fn emit_styled_paragraph_block(
    style: &ParagraphStyle,
    dir: ResolvedDir,
    body: &str,
    extra_rules: Option<&str>,
    out: &mut String,
) {
    let block_args = build_block_args(style);
    let par_args = build_par_args(style);
    let (align_name, _) = map_alignment(style.alignment);

    let padded_body = wrap_with_indent_pad(style, dir, body);

    let _ = writeln!(out, "#block({block_args})[");
    let _ = writeln!(out, "  #set text(dir: {})", dir.typst_dir());
    let _ = writeln!(out, "  #set par({par_args})");
    let _ = writeln!(out, "  #set align({align_name})");
    if let Some(rules) = extra_rules {
        let _ = write!(out, "  {rules}");
    }
    let _ = writeln!(out, "  {padded_body}");
    out.push_str("]\n");
}

fn build_block_args(style: &ParagraphStyle) -> String {
    let mut args = vec![
        "width: 100%".to_string(),
        format!("above: {}", twips_u32_to_pt_str(style.spacing.before_twips)),
        format!("below: {}", twips_u32_to_pt_str(style.spacing.after_twips)),
    ];
    if style.keep_next == Some(true) {
        args.push("sticky: true".to_string());
    }
    if style.keep_lines == Some(true) {
        args.push("breakable: false".to_string());
    }
    args.join(", ")
}

fn build_par_args(style: &ParagraphStyle) -> String {
    let (_, justify) = map_alignment(style.alignment);
    let leading = match style.spacing.line {
        LineSpacing::Multiple { factor } => {
            let em = (0.65 * factor).clamp(0.15, 4.0);
            format!("{em:.2}em")
        }
        LineSpacing::Exact { twips } | LineSpacing::AtLeast { twips } => twips_u32_to_pt_str(twips),
    };

    let mut args = vec![format!("leading: {leading}"), format!("justify: {justify}")];

    let first_line = style.indent.first_line_twips;
    if first_line > 0 {
        args.push(format!(
            "first-line-indent: (amount: {}, all: true)",
            twips_i32_to_pt_str(first_line)
        ));
    } else if first_line < 0 {
        let abs_twips = first_line.saturating_abs();
        args.push(format!(
            "hanging-indent: {}",
            twips_i32_to_pt_str(abs_twips)
        ));
    }

    args.join(", ")
}

fn wrap_with_indent_pad(style: &ParagraphStyle, dir: ResolvedDir, inner: &str) -> String {
    let start_twips = style.indent.start_twips.max(0);
    let end_twips = style.indent.end_twips.max(0);
    let (left_twips, right_twips) = match dir {
        ResolvedDir::Rtl => (end_twips, start_twips),
        ResolvedDir::Ltr => (start_twips, end_twips),
    };

    if left_twips == 0 && right_twips == 0 {
        return inner.to_string();
    }

    format!(
        "#pad(left: {}, right: {})[{inner}]",
        twips_i32_to_pt_str(left_twips),
        twips_i32_to_pt_str(right_twips)
    )
}

fn heading_default_size_pt(level: u8) -> &'static str {
    match level {
        1 => "20pt",
        2 => "16pt",
        3 => "13.5pt",
        4 => "12pt",
        5 => "11pt",
        _ => "10.5pt",
    }
}

fn map_alignment(alignment: TextAlignment) -> (&'static str, bool) {
    match alignment {
        TextAlignment::Start => ("start", false),
        TextAlignment::End => ("end", false),
        TextAlignment::Left => ("left", false),
        TextAlignment::Right => ("right", false),
        TextAlignment::Center => ("center", false),
        TextAlignment::Justify => ("start", true),
    }
}

fn serialize_inlines(
    inlines: &[InlineNode],
    parent_dir: ResolvedDir,
    media: &mut MediaRegistry,
    out: &mut String,
) {
    for inline in inlines {
        match inline {
            InlineNode::Text(run) => out.push_str(&serialize_text_run(run, parent_dir)),
            InlineNode::Hyperlink(link) => {
                out.push_str(&serialize_hyperlink(link, parent_dir));
            }
            InlineNode::Image(img) => out.push_str(&serialize_image(img, media)),
            InlineNode::HardBreak => out.push_str(" \\ \n"),
            InlineNode::Tab => out.push_str("#h(2em)"),
        }
    }
}

fn serialize_text_run(run: &TextRun, parent_dir: ResolvedDir) -> String {
    let escaped = escape_typst_text(&run.text);
    let style = &run.style;

    let effective_dir = match style.direction {
        Some(TextDirection::Ltr) => ResolvedDir::Ltr,
        Some(TextDirection::Rtl) => ResolvedDir::Rtl,
        Some(TextDirection::Auto) => {
            detect_first_strong_dir_in_str(&run.text).unwrap_or(parent_dir)
        }
        None => parent_dir,
    };

    let font_family = style
        .font_family
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let cs_font_family = style
        .cs_font_family
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut text_args = Vec::new();
    if font_family.is_some() || cs_font_family.is_some() {
        text_args.push(format!(
            "font: {}",
            format_font_tuple(effective_dir, font_family, cs_font_family)
        ));
    }
    if let Some(size) = style.font_size_pt {
        text_args.push(format!("size: {}", format_pt(size)));
    }
    if let Some(color) = &style.color {
        text_args.push(format!("fill: rgb(\"{}\")", escape_typst_string(color)));
    }
    if let Some(bold) = style.bold {
        let weight = if bold { "bold" } else { "regular" };
        text_args.push(format!("weight: \"{weight}\""));
    }
    if let Some(italic) = style.italic {
        let font_style = if italic { "italic" } else { "normal" };
        text_args.push(format!("style: \"{font_style}\""));
    }
    if style.direction.is_some() {
        text_args.push(format!("dir: {}", effective_dir.typst_dir()));
    }

    let mut rendered = if text_args.is_empty() {
        escaped
    } else {
        format!("#text({})[{escaped}]", text_args.join(", "))
    };

    if style
        .underline
        .is_some_and(|u| u != UnderlineStyle::None)
    {
        rendered = format!("#underline[{rendered}]");
    }
    if style.strikethrough == Some(true) {
        rendered = format!("#strike[{rendered}]");
    }
    if let Some(bg) = &style.background_color {
        rendered = format!(
            "#highlight(fill: rgb(\"{}\"))[{rendered}]",
            escape_typst_string(bg)
        );
    }
    match style.script {
        Some(ScriptPosition::Superscript) => {
            rendered = format!("#super[{rendered}]");
        }
        Some(ScriptPosition::Subscript) => {
            rendered = format!("#sub[{rendered}]");
        }
        Some(ScriptPosition::Normal) | None => {}
    }

    rendered
}

fn serialize_hyperlink(link: &HyperlinkInline, parent_dir: ResolvedDir) -> String {
    let mut inner = String::new();
    for run in &link.runs {
        inner.push_str(&serialize_text_run(run, parent_dir));
    }
    format!("#link(\"{}\")[{inner}]", escape_typst_string(&link.href))
}

fn serialize_image(img: &ImageInline, media: &mut MediaRegistry) -> String {
    let virtual_path = media.register(img);
    let mut args = vec![format!("\"{}\"", escape_typst_string(&virtual_path))];

    if let Some(w_twips) = img.width_twips {
        args.push(format!("width: {}", twips_u32_to_pt_str(w_twips)));
    }
    if let Some(h_twips) = img.height_twips {
        args.push(format!("height: {}", twips_u32_to_pt_str(h_twips)));
    }
    if let Some(alt) = img.alt.as_deref().filter(|s| !s.is_empty()) {
        args.push(format!("alt: \"{}\"", escape_typst_string(alt)));
    }

    // `#image` is block-level in Typst and must be boxed inside inline/paragraph contexts.
    format!("#box[#image({})]", args.join(", "))
}

fn serialize_list(
    list: &ListBlock,
    parent_dir: ResolvedDir,
    media: &mut MediaRegistry,
    out: &mut String,
) {
    if list.items.is_empty() {
        return;
    }

    let list_dir = resolve_list_dir(list, parent_dir);
    let body = serialize_list_inner(list, list_dir, media);
    let _ = writeln!(out, "#[\n  #set text(dir: {})\n  {body}\n]", list_dir.typst_dir());
}

fn serialize_list_inner(
    list: &ListBlock,
    list_dir: ResolvedDir,
    media: &mut MediaRegistry,
) -> String {
    if list.items.is_empty() {
        return String::new();
    }

    let mut rendered_items = Vec::with_capacity(list.items.len());
    for item in &list.items {
        rendered_items.push(serialize_list_item(item, list_dir, media));
    }

    match list.kind {
        ListKind::Bullet => format!("#list({})", rendered_items.join(", ")),
        ListKind::Ordered => {
            let numbering = match list.number_format.unwrap_or(ListNumberFormat::Decimal) {
                ListNumberFormat::Decimal => "1.",
                ListNumberFormat::Persian => "۱.",
                ListNumberFormat::LowerLetter => "a.",
                ListNumberFormat::UpperLetter => "A.",
                ListNumberFormat::LowerRoman => "i.",
                ListNumberFormat::UpperRoman => "I.",
            };
            let start = list.start_index.unwrap_or(1).max(1);
            format!(
                "#enum(numbering: \"{numbering}\", start: {start}, {})",
                rendered_items.join(", ")
            )
        }
    }
}

fn serialize_list_item(
    item: &ListItem,
    list_dir: ResolvedDir,
    media: &mut MediaRegistry,
) -> String {
    let item_dir = resolve_inlines_dir(item.paragraph_style.direction, &item.inlines, list_dir);

    let mut item_content = String::new();
    if !item.inlines.is_empty() {
        let mut inline_str = String::new();
        serialize_inlines(&item.inlines, item_dir, media, &mut inline_str);
        if item_dir != list_dir {
            let _ = write!(
                item_content,
                "#text(dir: {})[{inline_str}]",
                item_dir.typst_dir()
            );
        } else {
            item_content.push_str(&inline_str);
        }
    }

    for child in &item.children {
        if child.items.is_empty() {
            continue;
        }
        let child_dir = resolve_list_dir(child, item_dir);
        let child_markup = serialize_list_inner(child, child_dir, media);
        if !item_content.is_empty() {
            item_content.push('\n');
        }
        if child_dir != list_dir {
            let _ = write!(
                item_content,
                "#[#set text(dir: {}); {child_markup}]",
                child_dir.typst_dir()
            );
        } else {
            item_content.push_str(&child_markup);
        }
    }

    format!("[{item_content}]")
}

fn serialize_table(table: &TableBlock, media: &mut MediaRegistry, out: &mut String) {
    if table.rows.is_empty() {
        return;
    }

    // Typst automatically flips visual column 0 to the right when `#set text(dir: rtl)`
    // is active. Never reverse `column_widths_twips` or `row.cells` here.
    let table_dir = if table.props.bidi_visual {
        ResolvedDir::Rtl
    } else {
        ResolvedDir::Ltr
    };

    let columns_expr = if !table.props.column_widths_twips.is_empty() {
        let widths: Vec<String> = table
            .props
            .column_widths_twips
            .iter()
            .map(|&w| twips_u32_to_pt_str(w))
            .collect();
        format!("({},)", widths.join(", "))
    } else {
        let max_cols = table
            .rows
            .iter()
            .map(|row| row.cells.iter().map(|c| c.col_span).sum::<u32>())
            .max()
            .unwrap_or(1)
            .max(1);
        let cols: Vec<&str> = std::iter::repeat_n("1fr", max_cols as usize).collect();
        format!("({},)", cols.join(", "))
    };

    let has_row_heights = table
        .rows
        .iter()
        .any(|r| r.height_twips.is_some_and(|h| h > 0));
    let rows_arg = if has_row_heights {
        let heights: Vec<String> = table
            .rows
            .iter()
            .map(|r| match r.height_twips.filter(|&h| h > 0) {
                Some(h) => twips_u32_to_pt_str(h),
                None => "auto".to_string(),
            })
            .collect();
        Some(format!("rows: ({},)", heights.join(", ")))
    } else {
        None
    };

    let table_stroke = resolve_table_default_stroke(table.props.borders.as_ref());
    let header_row_count = table.rows.iter().take_while(|row| row.is_header).count();
    let total_rows = table.rows.len();

    let mut table_args = vec![
        format!("columns: {columns_expr}"),
        format!("stroke: {table_stroke}"),
    ];
    if let Some(rows_expr) = rows_arg {
        table_args.push(rows_expr);
    }

    if header_row_count > 0 {
        let mut header_cells = Vec::new();
        for (row_idx, row) in table.rows.iter().take(header_row_count).enumerate() {
            let total_cols = row.cells.len();
            for (col_idx, cell) in row.cells.iter().enumerate() {
                header_cells.push(serialize_table_cell(
                    cell,
                    row_idx,
                    total_rows,
                    col_idx,
                    total_cols,
                    table_dir,
                    table.props.borders.as_ref(),
                    media,
                ));
            }
        }
        table_args.push(format!("table.header(\n    {}\n  )", header_cells.join(",\n    ")));
    }

    for (offset, row) in table.rows.iter().skip(header_row_count).enumerate() {
        let row_idx = header_row_count + offset;
        let total_cols = row.cells.len();
        for (col_idx, cell) in row.cells.iter().enumerate() {
            table_args.push(serialize_table_cell(
                cell,
                row_idx,
                total_rows,
                col_idx,
                total_cols,
                table_dir,
                table.props.borders.as_ref(),
                media,
            ));
        }
    }

    let table_call = format!("#table(\n  {}\n)", table_args.join(",\n  "));
    let positioned_table = match table.props.alignment {
        TextAlignment::Center => format!("#align(center)[#set align(start); {table_call}]"),
        TextAlignment::End => format!("#align(end)[#set align(start); {table_call}]"),
        TextAlignment::Left => format!("#align(left)[#set align(start); {table_call}]"),
        TextAlignment::Right => format!("#align(right)[#set align(start); {table_call}]"),
        TextAlignment::Start | TextAlignment::Justify => table_call,
    };

    let _ = writeln!(
        out,
        "#[\n  #set text(dir: {})\n  {positioned_table}\n]",
        table_dir.typst_dir()
    );
}

#[allow(clippy::too_many_arguments)]
fn serialize_table_cell(
    cell: &TableCell,
    row_idx: usize,
    total_rows: usize,
    col_idx: usize,
    total_cols: usize,
    table_dir: ResolvedDir,
    table_borders: Option<&TableBorders>,
    media: &mut MediaRegistry,
) -> String {
    let mut args = Vec::new();
    if cell.col_span > 1 {
        args.push(format!("colspan: {}", cell.col_span));
    }
    if cell.row_span > 1 {
        args.push(format!("rowspan: {}", cell.row_span));
    }
    if let Some(valign) = cell.vertical_align {
        let v = match valign {
            VerticalAlignment::Top => "top",
            VerticalAlignment::Center => "horizon",
            VerticalAlignment::Bottom => "bottom",
        };
        args.push(format!("align: {v}"));
    }
    if let Some(bg) = &cell.background_color {
        args.push(format!("fill: rgb(\"{}\")", escape_typst_string(bg)));
    } else if cell.is_header {
        args.push(format!("fill: rgb(\"{DEFAULT_HEADER_CELL_FILL}\")"));
    }
    if let Some(pad) = cell.padding_twips {
        args.push(format!(
            "inset: (top: {}, right: {}, bottom: {}, left: {})",
            twips_u32_to_pt_str(pad.top_twips),
            twips_u32_to_pt_str(pad.right_twips),
            twips_u32_to_pt_str(pad.bottom_twips),
            twips_u32_to_pt_str(pad.left_twips),
        ));
    }
    if let Some(stroke_expr) = resolve_cell_stroke(
        cell,
        row_idx,
        total_rows,
        col_idx,
        total_cols,
        table_dir,
        table_borders,
    ) {
        args.push(format!("stroke: {stroke_expr}"));
    }

    let mut cell_body = String::new();
    for block in &cell.blocks {
        serialize_block(block, table_dir, media, &mut cell_body);
    }
    let trimmed_body = cell_body.trim_end_matches('\n');

    if args.is_empty() {
        format!("table.cell[{trimmed_body}]")
    } else {
        format!("table.cell({})[{trimmed_body}]", args.join(", "))
    }
}

fn resolve_table_default_stroke(borders: Option<&TableBorders>) -> String {
    let Some(tb) = borders else {
        return DEFAULT_TABLE_STROKE.to_string();
    };

    if let Some(spec) = tb
        .inside_horizontal
        .as_ref()
        .or(tb.inside_vertical.as_ref())
        .or(tb.top.as_ref())
        .or(tb.bottom.as_ref())
        .or(tb.left.as_ref())
        .or(tb.right.as_ref())
    {
        return format_border_spec(spec);
    }

    DEFAULT_TABLE_STROKE.to_string()
}

fn resolve_cell_stroke(
    cell: &TableCell,
    row_idx: usize,
    total_rows: usize,
    col_idx: usize,
    total_cols: usize,
    table_dir: ResolvedDir,
    table_borders: Option<&TableBorders>,
) -> Option<String> {
    let is_first_row = row_idx == 0;
    let is_last_row = row_idx + (cell.row_span as usize) >= total_rows;
    let is_first_col = col_idx == 0;
    let is_last_col = col_idx + 1 == total_cols;

    let (is_left_edge, is_right_edge) = match table_dir {
        ResolvedDir::Ltr => (is_first_col, is_last_col),
        ResolvedDir::Rtl => (is_last_col, is_first_col),
    };

    let tb_top = table_borders.and_then(|tb| {
        if is_first_row {
            tb.top.as_ref()
        } else {
            tb.inside_horizontal.as_ref()
        }
    });
    let tb_bottom = table_borders.and_then(|tb| {
        if is_last_row {
            tb.bottom.as_ref()
        } else {
            tb.inside_horizontal.as_ref()
        }
    });
    let tb_left = table_borders.and_then(|tb| {
        if is_left_edge {
            tb.left.as_ref()
        } else {
            tb.inside_vertical.as_ref()
        }
    });
    let tb_right = table_borders.and_then(|tb| {
        if is_right_edge {
            tb.right.as_ref()
        } else {
            tb.inside_vertical.as_ref()
        }
    });

    let cb = cell.borders.as_ref();
    let top = cb.and_then(|b| b.top.as_ref()).or(tb_top);
    let right = cb.and_then(|b| b.right.as_ref()).or(tb_right);
    let bottom = cb.and_then(|b| b.bottom.as_ref()).or(tb_bottom);
    let left = cb.and_then(|b| b.left.as_ref()).or(tb_left);

    let mut side_args = Vec::new();
    if let Some(spec) = top {
        side_args.push(format!("top: {}", format_border_spec(spec)));
    }
    if let Some(spec) = right {
        side_args.push(format!("right: {}", format_border_spec(spec)));
    }
    if let Some(spec) = bottom {
        side_args.push(format!("bottom: {}", format_border_spec(spec)));
    }
    if let Some(spec) = left {
        side_args.push(format!("left: {}", format_border_spec(spec)));
    }

    if side_args.is_empty() {
        None
    } else {
        Some(format!("({})", side_args.join(", ")))
    }
}

fn format_border_spec(spec: &BorderSpec) -> String {
    if spec.style == BorderStyle::None {
        return "none".to_string();
    }
    let pt = if spec.size_eighth_pt == 0 {
        0.5
    } else {
        spec.size_eighth_pt as f32 / 8.0
    };
    let color = format!("rgb(\"{}\")", escape_typst_string(&spec.color));
    match spec.style {
        BorderStyle::None => "none".to_string(),
        BorderStyle::Single | BorderStyle::Double => format!("{} + {color}", format_pt(pt)),
        BorderStyle::Dashed => format!(
            "(paint: {color}, thickness: {}, dash: \"dashed\")",
            format_pt(pt)
        ),
        BorderStyle::Dotted => format!(
            "(paint: {color}, thickness: {}, dash: \"dotted\")",
            format_pt(pt)
        ),
    }
}

fn resolve_doc_default_dir(doc: &KaghazDocument) -> ResolvedDir {
    let is_rtl_lang = doc
        .metadata
        .language
        .as_deref()
        .map(|l| l.trim().to_ascii_lowercase())
        .is_some_and(|l| l.starts_with("fa") || l.starts_with("ar"));
    if is_rtl_lang {
        ResolvedDir::Rtl
    } else {
        ResolvedDir::Ltr
    }
}

fn resolve_section_dir(section: &Section, doc_fallback: ResolvedDir) -> ResolvedDir {
    match section.page_setup.default_direction {
        TextDirection::Ltr => ResolvedDir::Ltr,
        TextDirection::Rtl => ResolvedDir::Rtl,
        TextDirection::Auto => doc_fallback,
    }
}

fn resolve_inlines_dir(
    dir: TextDirection,
    inlines: &[InlineNode],
    fallback: ResolvedDir,
) -> ResolvedDir {
    match dir {
        TextDirection::Ltr => ResolvedDir::Ltr,
        TextDirection::Rtl => ResolvedDir::Rtl,
        TextDirection::Auto => detect_first_strong_dir_in_inlines(inlines).unwrap_or(fallback),
    }
}

fn resolve_list_dir(list: &ListBlock, fallback: ResolvedDir) -> ResolvedDir {
    match list.direction {
        TextDirection::Ltr => ResolvedDir::Ltr,
        TextDirection::Rtl => ResolvedDir::Rtl,
        TextDirection::Auto => detect_first_strong_dir_in_list(list).unwrap_or(fallback),
    }
}

fn detect_first_strong_dir_in_list(list: &ListBlock) -> Option<ResolvedDir> {
    for item in &list.items {
        if let Some(dir) = detect_first_strong_dir_in_inlines(&item.inlines) {
            return Some(dir);
        }
        for child in &item.children {
            if let Some(dir) = detect_first_strong_dir_in_list(child) {
                return Some(dir);
            }
        }
    }
    None
}

fn detect_first_strong_dir_in_inlines(inlines: &[InlineNode]) -> Option<ResolvedDir> {
    for inline in inlines {
        match inline {
            InlineNode::Text(run) => {
                if let Some(dir) = detect_first_strong_dir_in_str(&run.text) {
                    return Some(dir);
                }
            }
            InlineNode::Hyperlink(link) => {
                for run in &link.runs {
                    if let Some(dir) = detect_first_strong_dir_in_str(&run.text) {
                        return Some(dir);
                    }
                }
            }
            InlineNode::Image(_) | InlineNode::HardBreak | InlineNode::Tab => {}
        }
    }
    None
}

fn detect_first_strong_dir_in_str(text: &str) -> Option<ResolvedDir> {
    for ch in text.chars() {
        if is_rtl_strong(ch) {
            return Some(ResolvedDir::Rtl);
        }
        if is_ltr_strong(ch) {
            return Some(ResolvedDir::Ltr);
        }
    }
    None
}

fn is_rtl_strong(ch: char) -> bool {
    matches!(
        ch,
        '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}'
    )
}

fn is_ltr_strong(ch: char) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}')
}

fn format_font_tuple(
    dir: ResolvedDir,
    font_family: Option<&str>,
    cs_font_family: Option<&str>,
) -> String {
    let mut families: Vec<String> = Vec::new();
    let mut push_unique = |name: &str| {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        if !families.iter().any(|f| f.eq_ignore_ascii_case(trimmed)) {
            families.push(trimmed.to_string());
        }
    };

    match dir {
        ResolvedDir::Rtl => {
            if let Some(cs) = cs_font_family {
                push_unique(cs);
            }
            if let Some(f) = font_family {
                push_unique(f);
            }
        }
        ResolvedDir::Ltr => {
            if let Some(f) = font_family {
                push_unique(f);
            }
            if let Some(cs) = cs_font_family {
                push_unique(cs);
            }
        }
    }

    for &fallback in dir.base_font_stack() {
        push_unique(fallback);
    }

    let quoted: Vec<String> = families
        .iter()
        .map(|f| format!("\"{}\"", escape_typst_string(f)))
        .collect();
    format!("({})", quoted.join(", "))
}

fn format_pt(pt: f32) -> String {
    let clean = if pt.abs() < 0.005 { 0.0 } else { pt };
    format!("{clean:.2}pt")
}

fn twips_u32_to_pt_str(twips: u32) -> String {
    let pt = i32::try_from(twips)
        .map(twips_to_pt)
        .unwrap_or_else(|_| twips as f32 / 20.0);
    format_pt(pt)
}

fn twips_i32_to_pt_str(twips: i32) -> String {
    format_pt(twips_to_pt(twips))
}

fn mime_to_extension(mime_type: &str) -> &'static str {
    match mime_type {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/svg+xml" => "svg",
        _ => "png",
    }
}

fn sanitize_media_id(raw_id: &str) -> String {
    let stem = raw_id
        .rsplit_once('.')
        .map(|(prefix, _)| prefix)
        .filter(|prefix| !prefix.is_empty())
        .unwrap_or(raw_id);
    let sanitized: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if sanitized.is_empty() {
        "media".to_string()
    } else {
        sanitized
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document_model::{
        CellPadding, DocumentMetadata, PageMargins, PageOrientation, PageSetup, PageSizePreset,
        ParagraphIndent, ParagraphSpacing, TableBorders, TableProps, TableRow, TextRunStyle,
    };
    use crate::error::AppErrorCode;
    use pretty_assertions::assert_eq;

    #[test]
    fn escapes_typst_text_specials_newlines_and_preserves_persian_zwnj() {
        let input = "سلام می‌روم! #tag $x$ *bold* _it_ `code` <a@b> [x] ~ = - + // https://kaghaz.dev \"hi\" 'q'\r\nخط دوم";
        let escaped = escape_typst_text(input);

        assert!(escaped.contains("می\u{200C}روم!"));
        assert!(escaped.contains("\\#tag"));
        assert!(escaped.contains("\\$x\\$"));
        assert!(escaped.contains("\\*bold\\*"));
        assert!(escaped.contains("\\_it\\_"));
        assert!(escaped.contains("\\`code\\`"));
        assert!(escaped.contains("\\<a\\@b\\>"));
        assert!(escaped.contains("\\[x\\]"));
        assert!(escaped.contains("\\~ \\= \\- \\+ \\/\\/"));
        assert!(escaped.contains("https\\:\\/\\/kaghaz.dev"));
        assert!(escaped.contains("\\\"hi\\\""));
        assert!(escaped.contains("\\'q\\'"));
        assert!(!escaped.contains('\r'));
        assert!(escaped.contains(" \\ \nخط دوم"));
    }

    #[test]
    fn escapes_typst_string_literals() {
        let input = "a\\b\"c\"\n\r\t";
        assert_eq!(escape_typst_string(input), "a\\\\b\\\"c\\\"\\n\\r\\t");
    }

    #[test]
    fn validates_document_before_serialization() {
        let bad = KaghazDocument {
            schema_version: 99,
            ..KaghazDocument::default()
        };
        let err = serialize_document_to_typst(&bad).unwrap_err();
        assert_eq!(err.code(), AppErrorCode::UnsupportedSchema);
    }

    #[test]
    fn serializes_metadata_rtl_ltr_paragraphs_headings_and_bidi_auto() {
        let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Auto);
        doc.metadata = DocumentMetadata {
            title: Some("گزارش \"کاغذ\"".to_string()),
            author: Some("Ho3yn".to_string()),
            language: Some("fa-IR".to_string()),
            ..DocumentMetadata::default()
        };
        doc.sections[0].page_setup = PageSetup {
            header_text: Some("سربرگ #1".to_string()),
            footer_text: Some("پاورقی".to_string()),
            show_page_numbers: Some(true),
            page_number_format: None,
            ..PageSetup::from_preset(
                PageSizePreset::A4,
                PageOrientation::Portrait,
                TextDirection::Auto,
            )
        };

        doc.sections[0].blocks = vec![
            BlockNode::Heading(HeadingBlock {
                id: "h-1".to_string(),
                level: 1,
                style: ParagraphStyle {
                    direction: TextDirection::Auto,
                    alignment: TextAlignment::Start,
                    spacing: ParagraphSpacing {
                        before_twips: 240,
                        after_twips: 120,
                        line: LineSpacing::Multiple { factor: 1.2 },
                    },
                    indent: ParagraphIndent::default(),
                    keep_next: Some(true),
                    keep_lines: Some(true),
                    page_break_before: None,
                },
                inlines: vec![InlineNode::Text(TextRun {
                    text: "عنوان اصلی".to_string(),
                    style: TextRunStyle {
                        cs_font_family: Some("Vazirmatn".to_string()),
                        color: Some("#0F172A".to_string()),
                        ..TextRunStyle::default()
                    },
                })],
            }),
            BlockNode::Paragraph(ParagraphBlock {
                id: "p-ltr".to_string(),
                style: ParagraphStyle {
                    direction: TextDirection::Auto,
                    alignment: TextAlignment::Justify,
                    spacing: ParagraphSpacing {
                        before_twips: 0,
                        after_twips: 160,
                        line: LineSpacing::Exact { twips: 360 },
                    },
                    indent: ParagraphIndent {
                        start_twips: 240,
                        end_twips: 0,
                        first_line_twips: 300,
                    },
                    keep_next: None,
                    keep_lines: None,
                    page_break_before: Some(true),
                },
                inlines: vec![
                    InlineNode::Text(TextRun {
                        text: "English paragraph ".to_string(),
                        style: TextRunStyle {
                            bold: Some(true),
                            italic: Some(true),
                            underline: Some(UnderlineStyle::Single),
                            strikethrough: Some(true),
                            background_color: Some("#FEF08A".to_string()),
                            script: Some(ScriptPosition::Superscript),
                            ..TextRunStyle::default()
                        },
                    }),
                    InlineNode::Hyperlink(HyperlinkInline {
                        href: "https://example.com/?q=a\"b".to_string(),
                        tooltip: None,
                        runs: vec![TextRun {
                            text: "Link".to_string(),
                            style: TextRunStyle {
                                color: Some("#2563EB".to_string()),
                                ..TextRunStyle::default()
                            },
                        }],
                    }),
                    InlineNode::Tab,
                    InlineNode::HardBreak,
                ],
            }),
            BlockNode::Paragraph(ParagraphBlock {
                id: "p-empty".to_string(),
                style: ParagraphStyle::default(),
                inlines: vec![],
            }),
        ];

        let markup = document_to_typst_markup(&doc).expect("serializes cleanly");

        assert!(markup.contains("#set document(title: \"گزارش \\\"کاغذ\\\"\", author: \"Ho3yn\")"));
        assert!(markup.contains("#set page(width: 595.30pt, height: 841.90pt"));
        assert!(markup.contains("counter(page).display(\"۱\")"));
        assert!(markup.contains("#grid(columns: (1fr, auto), align: (start, end)"));
        assert!(markup.contains("\"Vazirmatn\", \"Inter\", \"Noto Sans Arabic\", \"Noto Naskh Arabic\", \"Tahoma\", \"Segoe UI\", \"DejaVu Sans\", \"Libertinus Serif\""));
        assert!(markup.contains("fallback: true, size: 11pt, lang: \"fa\", dir: rtl"));
        assert!(markup.contains("#show heading: set text(size: 20pt, weight: \"bold\")"));
        assert!(markup.contains("#heading(level: 1)["));
        assert!(markup.contains("sticky: true, breakable: false"));
        assert!(markup.contains("#pagebreak(weak: true)"));
        assert!(markup.contains("justify: true"));
        assert!(markup.contains("leading: 18.00pt"));
        assert!(markup.contains("first-line-indent: (amount: 15.00pt, all: true)"));
        assert!(markup.contains("#pad(left: 12.00pt, right: 0.00pt)"));
        assert!(markup.contains("#super[#highlight(fill: rgb(\"#FEF08A\"))[#strike[#underline[#text(weight: \"bold\", style: \"italic\")[English paragraph ]]]]]"));
        assert!(markup.contains("#link(\"https://example.com/?q=a\\\"b\")[#text(fill: rgb(\"#2563EB\"))[Link]]"));
        assert!(markup.contains("#h(2em) \\ \n"));
        assert!(markup.contains("#par[\u{00A0}]"));
    }

    #[test]
    fn serializes_persian_ordered_and_nested_bullet_lists() {
        let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Rtl);
        doc.sections[0].blocks = vec![BlockNode::List(ListBlock {
            id: "list-1".to_string(),
            list_id: "1".to_string(),
            kind: ListKind::Ordered,
            number_format: Some(ListNumberFormat::Persian),
            start_index: Some(3),
            direction: TextDirection::Auto,
            items: vec![ListItem {
                id: "li-1".to_string(),
                paragraph_style: ParagraphStyle::default(),
                inlines: vec![InlineNode::Text(TextRun {
                    text: "مورد اول".to_string(),
                    style: TextRunStyle::default(),
                })],
                children: vec![ListBlock {
                    id: "list-2".to_string(),
                    list_id: "2".to_string(),
                    kind: ListKind::Bullet,
                    number_format: None,
                    start_index: None,
                    direction: TextDirection::Ltr,
                    items: vec![ListItem {
                        id: "li-2".to_string(),
                        paragraph_style: ParagraphStyle::default(),
                        inlines: vec![InlineNode::Text(TextRun {
                            text: "Sub item".to_string(),
                            style: TextRunStyle::default(),
                        })],
                        children: vec![],
                    }],
                }],
            }],
        })];

        let markup = document_to_typst_markup(&doc).expect("serializes list cleanly");
        assert!(markup.contains("#set text(dir: rtl)"));
        assert!(markup.contains("#enum(numbering: \"۱.\", start: 3, [مورد اول\n#[#set text(dir: ltr); #list([Sub item])]])"));
    }

    #[test]
    fn serializes_rtl_table_preserving_logical_column_order_with_header_and_spans() {
        let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Rtl);
        doc.sections[0].blocks = vec![BlockNode::Table(TableBlock {
            id: "tbl-1".to_string(),
            props: TableProps {
                bidi_visual: true,
                alignment: TextAlignment::Center,
                column_widths_twips: vec![3000, 6000],
                borders: Some(TableBorders {
                    top: Some(BorderSpec {
                        style: BorderStyle::Single,
                        size_eighth_pt: 8,
                        color: "#334155".to_string(),
                    }),
                    inside_horizontal: Some(BorderSpec {
                        style: BorderStyle::Single,
                        size_eighth_pt: 4,
                        color: "#CBD5E1".to_string(),
                    }),
                    ..TableBorders::default()
                }),
            },
            rows: vec![
                TableRow {
                    id: "r-hdr".to_string(),
                    is_header: true,
                    height_twips: Some(400),
                    cells: vec![TableCell {
                        id: "c-hdr".to_string(),
                        is_header: true,
                        col_span: 2,
                        row_span: 1,
                        width_twips: Some(9000),
                        vertical_align: Some(VerticalAlignment::Center),
                        background_color: None,
                        borders: None,
                        padding_twips: Some(CellPadding {
                            top_twips: 80,
                            right_twips: 120,
                            bottom_twips: 80,
                            left_twips: 120,
                        }),
                        blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                            id: "p-hdr".to_string(),
                            style: ParagraphStyle::default(),
                            inlines: vec![InlineNode::Text(TextRun {
                                text: "سرتیتر جدول".to_string(),
                                style: TextRunStyle::default(),
                            })],
                        })],
                    }],
                },
                TableRow {
                    id: "r-body".to_string(),
                    is_header: false,
                    height_twips: None,
                    cells: vec![
                        TableCell {
                            id: "c-col0".to_string(),
                            is_header: false,
                            col_span: 1,
                            row_span: 1,
                            width_twips: Some(3000),
                            vertical_align: Some(VerticalAlignment::Top),
                            background_color: Some("#FFFFFF".to_string()),
                            borders: None,
                            padding_twips: None,
                            blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                id: "p-col0".to_string(),
                                style: ParagraphStyle::default(),
                                inlines: vec![InlineNode::Text(TextRun {
                                    text: "ستون اول".to_string(),
                                    style: TextRunStyle::default(),
                                })],
                            })],
                        },
                        TableCell {
                            id: "c-col1".to_string(),
                            is_header: false,
                            col_span: 1,
                            row_span: 1,
                            width_twips: Some(6000),
                            vertical_align: Some(VerticalAlignment::Bottom),
                            background_color: None,
                            borders: None,
                            padding_twips: None,
                            blocks: vec![BlockNode::Paragraph(ParagraphBlock {
                                id: "p-col1".to_string(),
                                style: ParagraphStyle::default(),
                                inlines: vec![InlineNode::Text(TextRun {
                                    text: "ستون دوم".to_string(),
                                    style: TextRunStyle::default(),
                                })],
                            })],
                        },
                    ],
                },
            ],
        })];

        let markup = document_to_typst_markup(&doc).expect("serializes table cleanly");

        // Column widths must remain in logical order (150.00pt, 300.00pt) while dir is rtl.
        assert!(markup.contains("#set text(dir: rtl)"));
        assert!(markup.contains("#align(center)[#set align(start); #table("));
        assert!(markup.contains("columns: (150.00pt, 300.00pt,)"));
        assert!(markup.contains("rows: (20.00pt, auto,)"));
        assert!(markup.contains("table.header("));
        assert!(markup.contains("colspan: 2, align: horizon, fill: rgb(\"#F8FAFC\")"));
        assert!(markup.contains("inset: (top: 4.00pt, right: 6.00pt, bottom: 4.00pt, left: 6.00pt)"));
        assert!(markup.contains("1.00pt + rgb(\"#334155\")"));
        // Logical cell order preserved: col0 precedes col1.
        let pos0 = markup.find("ستون اول").expect("col 0 present");
        let pos1 = markup.find("ستون دوم").expect("col 1 present");
        assert!(pos0 < pos1);
    }

    #[test]
    fn registers_deduplicated_virtual_media_refs_and_boxes_inline_images() {
        let mut doc = KaghazDocument::new_blank(PageSizePreset::A4, TextDirection::Ltr);
        let kaghaz_uri = "kaghaz-media://localhost/hero_logo.png".to_string();
        let data_uri = "data:image/jpeg;base64,/9j/4AAQSkZJRgABAQ==".to_string();

        doc.sections[0].blocks = vec![BlockNode::Paragraph(ParagraphBlock {
            id: "p-img".to_string(),
            style: ParagraphStyle::default(),
            inlines: vec![
                InlineNode::Image(ImageInline {
                    data_uri: kaghaz_uri.clone(),
                    mime_type: "image/PNG".to_string(),
                    width_twips: Some(2880),
                    height_twips: Some(1440),
                    alt: Some("Logo \"Kaghaz\"".to_string()),
                }),
                InlineNode::Image(ImageInline {
                    data_uri: data_uri.clone(),
                    mime_type: "image/jpeg".to_string(),
                    width_twips: Some(1440),
                    height_twips: None,
                    alt: None,
                }),
                InlineNode::Image(ImageInline {
                    data_uri: kaghaz_uri.clone(),
                    mime_type: "image/png".to_string(),
                    width_twips: None,
                    height_twips: None,
                    alt: None,
                }),
            ],
        })];

        let bundle = serialize_document_to_typst(&doc).expect("serializes images cleanly");

        assert_eq!(
            bundle.media_refs,
            vec![
                VirtualMediaRef {
                    virtual_path: "/media/hero_logo-1.png".to_string(),
                    source_uri: kaghaz_uri,
                    mime_type: "image/png".to_string(),
                },
                VirtualMediaRef {
                    virtual_path: "/media/inline-2.jpg".to_string(),
                    source_uri: data_uri,
                    mime_type: "image/jpeg".to_string(),
                },
            ]
        );
        assert!(bundle.markup.contains(
            "#box[#image(\"/media/hero_logo-1.png\", width: 144.00pt, height: 72.00pt, alt: \"Logo \\\"Kaghaz\\\"\")]"
        ));
        assert!(
            bundle
                .markup
                .contains("#box[#image(\"/media/inline-2.jpg\", width: 72.00pt)]")
        );
        assert!(
            bundle
                .markup
                .contains("#box[#image(\"/media/hero_logo-1.png\")]")
        );
    }

    #[test]
    fn emits_section_pagebreaks_and_decimal_page_numbers() {
        let mut doc = KaghazDocument::new_blank(PageSizePreset::Letter, TextDirection::Ltr);
        let mut sec2 = Section {
            id: "sec-2".to_string(),
            page_setup: PageSetup::from_preset(
                PageSizePreset::A4,
                PageOrientation::Landscape,
                TextDirection::Rtl,
            ),
            blocks: vec![],
        };
        sec2.page_setup.margins = PageMargins::default();
        sec2.page_setup.show_page_numbers = Some(true);
        sec2.page_setup.page_number_format = Some(PageNumberFormat::Decimal);
        doc.sections.push(sec2);

        let markup = document_to_typst_markup(&doc).expect("multi-section serializes");
        assert!(markup.contains("#pagebreak(weak: true)\n\n#set page("));
        assert!(markup.contains("counter(page).display(\"1\")"));
    }
}
