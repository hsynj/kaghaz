//! Reconstructs nested hierarchical `ListBlock` trees from flat OOXML `(numId, ilvl)` paragraphs.

use uuid::Uuid;

use crate::document_model::{
    BlockNode, InlineNode, ListBlock, ListItem, ListKind, ListNumberFormat, ParagraphStyle,
    TextDirection,
};

use super::numbering::NumberingMap;

/// Flat sequence item emitted by `document_xml` before list grouping.
#[derive(Debug, Clone)]
pub enum SectionItem {
    Block(BlockNode),
    ListParagraph {
        num_id: String,
        ilvl: u32,
        style: ParagraphStyle,
        inlines: Vec<InlineNode>,
    },
}

/// Converts flat `SectionItem`s into normalized `Vec<BlockNode>` with nested `ListBlock` trees.
pub fn group_section_items(items: Vec<SectionItem>, numbering: &NumberingMap) -> Vec<BlockNode> {
    let mut blocks = Vec::new();
    let mut active_list: Option<ListBlock> = None;

    for item in items {
        match item {
            SectionItem::Block(block) => {
                if let Some(list) = active_list.take() {
                    blocks.push(BlockNode::List(list));
                }
                blocks.push(block);
            }
            SectionItem::ListParagraph {
                num_id,
                ilvl,
                style,
                inlines,
            } => {
                let resolved = numbering.resolve(&num_id, ilvl);
                let new_item = ListItem {
                    id: Uuid::new_v4().to_string(),
                    paragraph_style: style.clone(),
                    inlines,
                    children: Vec::new(),
                };

                if ilvl == 0 {
                    let same_top_list = active_list
                        .as_ref()
                        .is_some_and(|list| list.list_id == num_id);

                    if !same_top_list {
                        if let Some(prev) = active_list.take() {
                            blocks.push(BlockNode::List(prev));
                        }
                        active_list = Some(ListBlock {
                            id: Uuid::new_v4().to_string(),
                            list_id: num_id,
                            kind: resolved.kind,
                            number_format: resolved.number_format,
                            start_index: resolved.start_index,
                            direction: style.direction,
                            items: vec![new_item],
                        });
                    } else if let Some(list) = active_list.as_mut() {
                        list.items.push(new_item);
                    }
                } else if let Some(root) = active_list.as_mut() {
                    insert_nested_item(
                        root,
                        ilvl,
                        &num_id,
                        resolved.kind,
                        resolved.number_format,
                        resolved.start_index,
                        style.direction,
                        new_item,
                    );
                } else {
                    // Orphaned ilvl > 0 at the start of a section: promote cleanly into a root list.
                    active_list = Some(ListBlock {
                        id: Uuid::new_v4().to_string(),
                        list_id: num_id,
                        kind: resolved.kind,
                        number_format: resolved.number_format,
                        start_index: resolved.start_index,
                        direction: style.direction,
                        items: vec![new_item],
                    });
                }
            }
        }
    }

    if let Some(list) = active_list.take() {
        blocks.push(BlockNode::List(list));
    }

    blocks
}

#[allow(clippy::too_many_arguments)]
fn insert_nested_item(
    current_list: &mut ListBlock,
    remaining_depth: u32,
    num_id: &str,
    kind: ListKind,
    number_format: Option<ListNumberFormat>,
    start_index: Option<u32>,
    direction: TextDirection,
    new_item: ListItem,
) {
    if remaining_depth == 0 {
        current_list.items.push(new_item);
        return;
    }

    if current_list.items.is_empty() {
        // Ensure parent item exists if levels jumped (e.g. 0 -> 2).
        current_list.items.push(ListItem {
            id: Uuid::new_v4().to_string(),
            paragraph_style: ParagraphStyle {
                direction,
                ..ParagraphStyle::default()
            },
            inlines: Vec::new(),
            children: Vec::new(),
        });
    }

    let Some(parent_item) = current_list.items.last_mut() else {
        return;
    };

    if remaining_depth == 1 {
        let reuse_child = parent_item.children.last().is_some_and(|child| {
            child.list_id == num_id && child.kind == kind && child.number_format == number_format
        });

        if reuse_child {
            if let Some(child_list) = parent_item.children.last_mut() {
                child_list.items.push(new_item);
            }
        } else {
            parent_item.children.push(ListBlock {
                id: Uuid::new_v4().to_string(),
                list_id: num_id.to_string(),
                kind,
                number_format,
                start_index,
                direction,
                items: vec![new_item],
            });
        }
        return;
    }

    if parent_item.children.is_empty() {
        parent_item.children.push(ListBlock {
            id: Uuid::new_v4().to_string(),
            list_id: num_id.to_string(),
            kind,
            number_format,
            start_index,
            direction,
            items: Vec::new(),
        });
    }

    if let Some(child_list) = parent_item.children.last_mut() {
        insert_nested_item(
            child_list,
            remaining_depth - 1,
            num_id,
            kind,
            number_format,
            start_index,
            direction,
            new_item,
        );
    }
}
