//! Generates `word/numbering.xml` and maps hierarchical `ListBlock`s to OOXML `numId`.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};
use std::collections::HashMap;
use std::io::Cursor;

use crate::document_model::{BlockNode, KaghazDocument, ListBlock, ListKind, ListNumberFormat};
use crate::error::AppError;

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

#[derive(Debug, Clone)]
struct LevelSpec {
    ilvl: u32,
    kind: ListKind,
    number_format: Option<ListNumberFormat>,
    start_index: Option<u32>,
}

#[derive(Debug, Clone)]
struct AbstractListDef {
    num_id: String,
    levels: HashMap<u32, LevelSpec>,
}

/// Registry mapping `ListBlock.id` -> assigned OOXML `w:numId` across the document.
#[derive(Debug, Clone, Default)]
pub struct NumberingRegistry {
    defs: Vec<AbstractListDef>,
    list_id_to_num_id: HashMap<String, String>,
}

impl NumberingRegistry {
    pub fn collect(doc: &KaghazDocument) -> Self {
        let mut reg = Self::default();
        for section in &doc.sections {
            reg.scan_blocks(&section.blocks);
        }
        reg
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    pub fn num_id_for(&self, list_block_id: &str) -> Option<&str> {
        self.list_id_to_num_id
            .get(list_block_id)
            .map(String::as_str)
    }

    fn scan_blocks(&mut self, blocks: &[BlockNode]) {
        for block in blocks {
            match block {
                BlockNode::List(list) => {
                    let num_id = (self.defs.len() + 1).to_string();
                    let mut levels = HashMap::new();
                    self.collect_list_levels(list, 0, &num_id, &mut levels);
                    self.defs.push(AbstractListDef { num_id, levels });
                }
                BlockNode::Table(table) => {
                    for row in &table.rows {
                        for cell in &row.cells {
                            self.scan_blocks(&cell.blocks);
                        }
                    }
                }
                BlockNode::Paragraph(_) | BlockNode::Heading(_) => {}
            }
        }
    }

    fn collect_list_levels(
        &mut self,
        list: &ListBlock,
        ilvl: u32,
        num_id: &str,
        levels: &mut HashMap<u32, LevelSpec>,
    ) {
        self.list_id_to_num_id
            .insert(list.id.clone(), num_id.to_string());
        levels.entry(ilvl).or_insert(LevelSpec {
            ilvl,
            kind: list.kind,
            number_format: list.number_format,
            start_index: list.start_index,
        });

        for item in &list.items {
            for child in &item.children {
                self.collect_list_levels(child, (ilvl + 1).min(8), num_id, levels);
            }
        }
    }
}

/// Emits `word/numbering.xml` for all registered lists.
pub fn build_numbering_xml(registry: &NumberingRegistry) -> Result<String, AppError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))))
        .map_err(xml_err)?;

    let mut root = BytesStart::new("w:numbering");
    root.push_attribute(("xmlns:w", W_NS));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;

    for def in &registry.defs {
        let mut abs = BytesStart::new("w:abstractNum");
        abs.push_attribute(("w:abstractNumId", def.num_id.as_str()));
        writer.write_event(Event::Start(abs)).map_err(xml_err)?;

        let mut ilvls: Vec<u32> = def.levels.keys().copied().collect();
        ilvls.sort_unstable();

        for ilvl in ilvls {
            let spec = &def.levels[&ilvl];
            let mut lvl = BytesStart::new("w:lvl");
            let ilvl_str = spec.ilvl.to_string();
            lvl.push_attribute(("w:ilvl", ilvl_str.as_str()));
            writer.write_event(Event::Start(lvl)).map_err(xml_err)?;

            let start_val = spec.start_index.unwrap_or(1).to_string();
            write_val_elem(&mut writer, "w:start", &start_val)?;

            let num_fmt = match spec.kind {
                ListKind::Bullet => "bullet",
                ListKind::Ordered => match spec.number_format.unwrap_or(ListNumberFormat::Decimal) {
                    ListNumberFormat::Decimal => "decimal",
                    ListNumberFormat::Persian => "hindiNumbers",
                    ListNumberFormat::LowerLetter => "lowerLetter",
                    ListNumberFormat::UpperLetter => "upperLetter",
                    ListNumberFormat::LowerRoman => "lowerRoman",
                    ListNumberFormat::UpperRoman => "upperRoman",
                },
            };
            write_val_elem(&mut writer, "w:numFmt", num_fmt)?;

            let lvl_text = match spec.kind {
                ListKind::Bullet => {
                    if spec.ilvl % 2 == 0 {
                        "•".to_string()
                    } else {
                        "◦".to_string()
                    }
                }
                ListKind::Ordered => format!("%{}.", spec.ilvl + 1),
            };
            write_val_elem(&mut writer, "w:lvlText", &lvl_text)?;
            write_val_elem(&mut writer, "w:lvlJc", "start")?;

            writer
                .write_event(Event::Start(BytesStart::new("w:pPr")))
                .map_err(xml_err)?;
            let left_twips = ((spec.ilvl + 1) * 720).to_string();
            let mut ind = BytesStart::new("w:ind");
            ind.push_attribute(("w:left", left_twips.as_str()));
            ind.push_attribute(("w:hanging", "360"));
            writer.write_event(Event::Empty(ind)).map_err(xml_err)?;
            writer
                .write_event(Event::End(BytesEnd::new("w:pPr")))
                .map_err(xml_err)?;

            writer
                .write_event(Event::End(BytesEnd::new("w:lvl")))
                .map_err(xml_err)?;
        }

        writer
            .write_event(Event::End(BytesEnd::new("w:abstractNum")))
            .map_err(xml_err)?;
    }

    for def in &registry.defs {
        let mut num = BytesStart::new("w:num");
        num.push_attribute(("w:numId", def.num_id.as_str()));
        writer.write_event(Event::Start(num)).map_err(xml_err)?;
        write_val_elem(&mut writer, "w:abstractNumId", &def.num_id)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:num")))
            .map_err(xml_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:numbering")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes)
        .map_err(|e| AppError::internal_with_details("UTF-8 error in word/numbering.xml", e.to_string()))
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

fn xml_err(err: std::io::Error) -> AppError {
    AppError::internal_with_details("Failed writing word/numbering.xml", err.to_string())
}
