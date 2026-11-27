//! Generates `_rels/.rels` and `word/_rels/document.xml.rels` (hyperlinks & embedded images).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};
use std::collections::HashMap;
use std::io::Cursor;

use crate::document_model::{
    BlockNode, ImageInline, InlineNode, KaghazDocument, ListBlock, TableBlock,
    extract_kaghaz_media_id,
};
use crate::error::AppError;

/// Assigned external hyperlink relationship table (`href -> rId`).
#[derive(Debug, Clone, Default)]
pub struct HyperlinkRegistry {
    href_to_rid: HashMap<String, String>,
    ordered_entries: Vec<(String, String)>,
}

impl HyperlinkRegistry {
    /// Collects every `InlineNode::Hyperlink` across all sections, lists, and tables.
    pub fn collect(doc: &KaghazDocument) -> Self {
        let mut reg = Self::default();
        for section in &doc.sections {
            reg.scan_blocks(&section.blocks);
        }
        reg
    }

    pub fn rid_for(&self, href: &str) -> Option<&str> {
        self.href_to_rid.get(href).map(String::as_str)
    }

    fn register(&mut self, href: &str) {
        if !self.href_to_rid.contains_key(href) {
            let rid = format!("rIdLink{}", self.ordered_entries.len() + 1);
            self.href_to_rid.insert(href.to_string(), rid.clone());
            self.ordered_entries.push((rid, href.to_string()));
        }
    }

    fn scan_blocks(&mut self, blocks: &[BlockNode]) {
        for block in blocks {
            match block {
                BlockNode::Paragraph(p) => self.scan_inlines(&p.inlines),
                BlockNode::Heading(h) => self.scan_inlines(&h.inlines),
                BlockNode::List(list) => self.scan_list(list),
                BlockNode::Table(table) => self.scan_table(table),
            }
        }
    }

    fn scan_list(&mut self, list: &ListBlock) {
        for item in &list.items {
            self.scan_inlines(&item.inlines);
            for child in &item.children {
                self.scan_list(child);
            }
        }
    }

    fn scan_table(&mut self, table: &TableBlock) {
        for row in &table.rows {
            for cell in &row.cells {
                self.scan_blocks(&cell.blocks);
            }
        }
    }

    fn scan_inlines(&mut self, inlines: &[InlineNode]) {
        for inline in inlines {
            if let InlineNode::Hyperlink(link) = inline {
                self.register(&link.href);
            }
        }
    }
}

/// Embedded raster media item serialized to `word/media/imageN.<ext>`.
#[derive(Debug, Clone)]
pub struct MediaItem {
    pub rid: String,
    pub rel_target: String,
    pub zip_path: String,
    pub extension: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

/// Registry of embedded images deduplicated by Data URI.
#[derive(Debug, Clone, Default)]
pub struct MediaRegistry {
    items: Vec<MediaItem>,
    uri_to_rid: HashMap<String, String>,
}

pub type MediaResolver<'a> = dyn Fn(&str) -> Option<(String, Vec<u8>)> + 'a;

impl MediaRegistry {
    pub fn collect(doc: &KaghazDocument) -> Result<Self, AppError> {
        Self::collect_with_resolver(doc, None)
    }

    pub fn collect_with_resolver(
        doc: &KaghazDocument,
        resolver: Option<&MediaResolver<'_>>,
    ) -> Result<Self, AppError> {
        let mut reg = Self::default();
        for section in &doc.sections {
            reg.scan_blocks(&section.blocks, resolver)?;
        }
        Ok(reg)
    }

    pub fn rid_for(&self, data_uri: &str) -> Option<&str> {
        self.uri_to_rid.get(data_uri).map(String::as_str)
    }

    pub fn items(&self) -> &[MediaItem] {
        &self.items
    }

    pub fn unique_content_types(&self) -> Vec<(&str, &str)> {
        let mut seen = HashMap::new();
        let mut out = Vec::new();
        for item in &self.items {
            if !seen.contains_key(item.extension.as_str()) {
                seen.insert(item.extension.as_str(), item.mime_type.as_str());
                out.push((item.extension.as_str(), item.mime_type.as_str()));
            }
        }
        out
    }

    fn register(
        &mut self,
        img: &ImageInline,
        resolver: Option<&MediaResolver<'_>>,
    ) -> Result<(), AppError> {
        if self.uri_to_rid.contains_key(&img.data_uri) {
            return Ok(());
        }

        let (resolved_mime, bytes) = if let Some(media_id) = extract_kaghaz_media_id(&img.data_uri)
        {
            let lookup = resolver.ok_or_else(|| {
                AppError::validation_with_details(
                    "Cannot resolve kaghaz-media:// URI without an active SessionState media store",
                    format!("Unresolved media_id '{media_id}'"),
                )
            })?;
            let (stored_mime, raw_bytes) = lookup(media_id).ok_or_else(|| {
                AppError::validation_with_details(
                    "Referenced kaghaz-media:// image was not found in SessionState media store",
                    format!("Missing media_id '{media_id}'"),
                )
            })?;
            let mime = if !img.mime_type.trim().is_empty() {
                img.mime_type.trim().to_ascii_lowercase()
            } else {
                stored_mime.to_ascii_lowercase()
            };
            (mime, raw_bytes)
        } else {
            let (mime_from_uri, b64_payload) = parse_data_uri(&img.data_uri)?;
            let decoded = BASE64_STANDARD.decode(b64_payload.trim()).map_err(|err| {
                AppError::validation_with_details(
                    "Invalid base64 image payload in ImageInline",
                    err.to_string(),
                )
            })?;
            let mime = if !img.mime_type.trim().is_empty() {
                img.mime_type.trim().to_ascii_lowercase()
            } else {
                mime_from_uri.to_ascii_lowercase()
            };
            (mime, decoded)
        };

        let ext = extension_for_mime(&resolved_mime);

        let idx = self.items.len() + 1;
        let rid = format!("rIdImg{idx}");
        let rel_target = format!("media/image{idx}.{ext}");
        let zip_path = format!("word/media/image{idx}.{ext}");

        self.uri_to_rid.insert(img.data_uri.clone(), rid.clone());
        self.items.push(MediaItem {
            rid,
            rel_target,
            zip_path,
            extension: ext.to_string(),
            mime_type: resolved_mime,
            bytes,
        });
        Ok(())
    }

    fn scan_blocks(
        &mut self,
        blocks: &[BlockNode],
        resolver: Option<&MediaResolver<'_>>,
    ) -> Result<(), AppError> {
        for block in blocks {
            match block {
                BlockNode::Paragraph(p) => self.scan_inlines(&p.inlines, resolver)?,
                BlockNode::Heading(h) => self.scan_inlines(&h.inlines, resolver)?,
                BlockNode::List(list) => self.scan_list(list, resolver)?,
                BlockNode::Table(table) => self.scan_table(table, resolver)?,
            }
        }
        Ok(())
    }

    fn scan_list(
        &mut self,
        list: &ListBlock,
        resolver: Option<&MediaResolver<'_>>,
    ) -> Result<(), AppError> {
        for item in &list.items {
            self.scan_inlines(&item.inlines, resolver)?;
            for child in &item.children {
                self.scan_list(child, resolver)?;
            }
        }
        Ok(())
    }

    fn scan_table(
        &mut self,
        table: &TableBlock,
        resolver: Option<&MediaResolver<'_>>,
    ) -> Result<(), AppError> {
        for row in &table.rows {
            for cell in &row.cells {
                self.scan_blocks(&cell.blocks, resolver)?;
            }
        }
        Ok(())
    }

    fn scan_inlines(
        &mut self,
        inlines: &[InlineNode],
        resolver: Option<&MediaResolver<'_>>,
    ) -> Result<(), AppError> {
        for inline in inlines {
            if let InlineNode::Image(img) = inline {
                self.register(img, resolver)?;
            }
        }
        Ok(())
    }
}

fn parse_data_uri(uri: &str) -> Result<(&str, &str), AppError> {
    let rest = uri.strip_prefix("data:").ok_or_else(|| {
        AppError::validation("ImageInline dataUri must start with 'data:'")
    })?;
    let (meta, payload) = rest.split_once(";base64,").ok_or_else(|| {
        AppError::validation("ImageInline dataUri must contain ';base64,'")
    })?;
    Ok((meta, payload))
}

fn extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        _ => "png",
    }
}

/// Emits `_rels/.rels`.
pub fn build_root_rels_xml() -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("Relationships");
    root.push_attribute((
        "xmlns",
        "http://schemas.openxmlformats.org/package/2006/relationships",
    ));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;

    write_rel(
        &mut writer,
        "rId1",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument",
        "word/document.xml",
        None,
    )?;
    write_rel(
        &mut writer,
        "rId2",
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
        "docProps/core.xml",
        None,
    )?;
    write_rel(
        &mut writer,
        "rId3",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties",
        "docProps/app.xml",
        None,
    )?;

    writer
        .write_event(Event::End(BytesEnd::new("Relationships")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in _rels/.rels", e.to_string()))
}

use super::header_footer_xml::HeaderFooterRegistry;

/// Emits `word/_rels/document.xml.rels`.
pub fn build_document_rels_xml(
    include_numbering: bool,
    hyperlinks: &HyperlinkRegistry,
    media: &MediaRegistry,
    headers_footers: &HeaderFooterRegistry,
) -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("Relationships");
    root.push_attribute((
        "xmlns",
        "http://schemas.openxmlformats.org/package/2006/relationships",
    ));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;

    write_rel(
        &mut writer,
        "rIdStyles",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles",
        "styles.xml",
        None,
    )?;

    if include_numbering {
        write_rel(
            &mut writer,
            "rIdNumbering",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering",
            "numbering.xml",
            None,
        )?;
    }

    for (rid, href) in &hyperlinks.ordered_entries {
        write_rel(
            &mut writer,
            rid,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
            href,
            Some("External"),
        )?;
    }

    for item in media.items() {
        write_rel(
            &mut writer,
            &item.rid,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
            &item.rel_target,
            None,
        )?;
    }

    for hdr in headers_footers.headers() {
        write_rel(
            &mut writer,
            &hdr.rid,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header",
            &hdr.rel_target,
            None,
        )?;
    }

    for ftr in headers_footers.footers() {
        write_rel(
            &mut writer,
            &ftr.rid,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer",
            &ftr.rel_target,
            None,
        )?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("Relationships")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|e| {
        AppError::internal_with_details("UTF-8 error in word/_rels/document.xml.rels", e.to_string())
    })
}

fn write_rel(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    id: &str,
    rel_type: &str,
    target: &str,
    target_mode: Option<&str>,
) -> Result<(), AppError> {
    let mut el = BytesStart::new("Relationship");
    el.push_attribute(("Id", id));
    el.push_attribute(("Type", rel_type));
    el.push_attribute(("Target", target));
    if let Some(mode) = target_mode {
        el.push_attribute(("TargetMode", mode));
    }
    writer.write_event(Event::Empty(el)).map_err(xml_err)
}

fn xml_err(err: std::io::Error) -> AppError {
    AppError::internal_with_details("Failed writing relationship XML", err.to_string())
}
