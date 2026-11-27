import type { JSONContent } from "@tiptap/core";
import type {
  BlockNode,
  HeadingBlock,
  InlineNode,
  KaghazDocument,
  ListBlock,
  ListItem,
  ParagraphBlock,
  ParagraphStyle,
  TableBlock,
  TableCell,
  TableRow,
  TextRunData,
  TextRunStyle,
} from "../types/ast";

type TipTapMark = NonNullable<JSONContent["marks"]>[number];

function textRunStyleToMarks(style: TextRunStyle): TipTapMark[] {
  const marks: TipTapMark[] = [];

  if (style.bold) {
    marks.push({ type: "bold" });
  }
  if (style.italic) {
    marks.push({ type: "italic" });
  }
  if (style.strikethrough) {
    marks.push({ type: "strike" });
  }
  if (style.underline && style.underline !== "none") {
    marks.push({
      type: "underline",
      attrs: { underlineStyle: style.underline },
    });
  }
  if (style.script && style.script !== "normal") {
    marks.push({
      type: "scriptPosition",
      attrs: { script: style.script },
    });
  }

  const hasTextStyle =
    style.fontFamily !== undefined ||
    style.csFontFamily !== undefined ||
    style.fontSizePt !== undefined ||
    style.color !== undefined ||
    style.backgroundColor !== undefined ||
    style.direction !== undefined;

  if (hasTextStyle) {
    marks.push({
      type: "textStyle",
      attrs: {
        fontFamily: style.fontFamily ?? null,
        csFontFamily: style.csFontFamily ?? null,
        fontSizePt: style.fontSizePt ?? null,
        color: style.color ?? null,
        backgroundColor: style.backgroundColor ?? null,
        direction: style.direction ?? null,
      },
    });
  }

  return marks;
}

function textRunDataToTipTap(
  run: TextRunData,
  extraMarks: TipTapMark[] = [],
): JSONContent | null {
  if (run.text.length === 0) {
    return null;
  }
  const marks = [...textRunStyleToMarks(run.style), ...extraMarks];
  return marks.length > 0
    ? { type: "text", text: run.text, marks }
    : { type: "text", text: run.text };
}

export function inlinesToTipTap(inlines: InlineNode[]): JSONContent[] {
  const content: JSONContent[] = [];

  for (const inline of inlines) {
    switch (inline.type) {
      case "text": {
        const node = textRunDataToTipTap(inline);
        if (node) {
          content.push(node);
        }
        break;
      }
      case "hyperlink": {
        const linkMark: TipTapMark = {
          type: "link",
          attrs: {
            href: inline.href,
            tooltip: inline.tooltip ?? null,
          },
        };
        for (const run of inline.runs) {
          const node = textRunDataToTipTap(run, [linkMark]);
          if (node) {
            content.push(node);
          }
        }
        break;
      }
      case "image": {
        content.push({
          type: "image",
          attrs: {
            src: inline.dataUri,
            mimeType: inline.mimeType,
            widthTwips: inline.widthTwips ?? null,
            heightTwips: inline.heightTwips ?? null,
            alt: inline.alt ?? null,
          },
        });
        break;
      }
      case "hardBreak": {
        content.push({ type: "hardBreak" });
        break;
      }
      case "tab": {
        content.push({ type: "tab" });
        break;
      }
    }
  }

  return content;
}

function paragraphStyleToAttrs(
  id: string,
  style: ParagraphStyle,
): Record<string, unknown> {
  return {
    id,
    dir: style.direction,
    alignment: style.alignment,
    spacing: {
      beforeTwips: style.spacing.beforeTwips,
      afterTwips: style.spacing.afterTwips,
      line: { ...style.spacing.line },
    },
    indent: {
      startTwips: style.indent.startTwips,
      endTwips: style.indent.endTwips,
      firstLineTwips: style.indent.firstLineTwips,
    },
    keepNext: style.keepNext,
    keepLines: style.keepLines,
    pageBreakBefore: style.pageBreakBefore,
  };
}

function paragraphToTipTap(block: ParagraphBlock): JSONContent {
  const content = inlinesToTipTap(block.inlines);
  return {
    type: "paragraph",
    attrs: paragraphStyleToAttrs(block.id, block.style),
    ...(content.length > 0 ? { content } : {}),
  };
}

function headingToTipTap(block: HeadingBlock): JSONContent {
  const content = inlinesToTipTap(block.inlines);
  return {
    type: "heading",
    attrs: {
      level: block.level,
      ...paragraphStyleToAttrs(block.id, block.style),
    },
    ...(content.length > 0 ? { content } : {}),
  };
}

function listItemToTipTap(item: ListItem): JSONContent {
  const inlineContent = inlinesToTipTap(item.inlines);
  const paragraphNode: JSONContent = {
    type: "paragraph",
    attrs: paragraphStyleToAttrs(item.id, item.paragraphStyle),
    ...(inlineContent.length > 0 ? { content: inlineContent } : {}),
  };

  const nestedLists = item.children.map(listToTipTap);

  return {
    type: "listItem",
    attrs: {
      id: item.id,
      alignment: item.paragraphStyle.alignment,
      spacing: {
        beforeTwips: item.paragraphStyle.spacing.beforeTwips,
        afterTwips: item.paragraphStyle.spacing.afterTwips,
        line: { ...item.paragraphStyle.spacing.line },
      },
      indent: {
        startTwips: item.paragraphStyle.indent.startTwips,
        endTwips: item.paragraphStyle.indent.endTwips,
        firstLineTwips: item.paragraphStyle.indent.firstLineTwips,
      },
      keepNext: item.paragraphStyle.keepNext,
      keepLines: item.paragraphStyle.keepLines,
      pageBreakBefore: item.paragraphStyle.pageBreakBefore,
    },
    content: [paragraphNode, ...nestedLists],
  };
}

function listToTipTap(block: ListBlock): JSONContent {
  const items = block.items.map(listItemToTipTap);

  if (block.kind === "ordered") {
    return {
      type: "orderedList",
      attrs: {
        id: block.id,
        listId: block.listId,
        dir: block.direction,
        numberFormat: block.numberFormat ?? "decimal",
        start: block.startIndex ?? 1,
      },
      content: items,
    };
  }

  return {
    type: "bulletList",
    attrs: {
      id: block.id,
      listId: block.listId,
      dir: block.direction,
    },
    content: items,
  };
}

function tableCellToTipTap(cell: TableCell): JSONContent {
  const content =
    cell.blocks.length > 0
      ? cell.blocks.map(blockToTipTap)
      : [{ type: "paragraph" }];

  return {
    type: cell.isHeader ? "tableHeader" : "tableCell",
    attrs: {
      id: cell.id,
      isHeader: cell.isHeader,
      colspan: cell.colSpan,
      rowspan: cell.rowSpan,
      widthTwips: cell.widthTwips,
      verticalAlign: cell.verticalAlign,
      backgroundColor: cell.backgroundColor,
      borders: cell.borders,
      paddingTwips: cell.paddingTwips,
    },
    content,
  };
}

function tableRowToTipTap(row: TableRow): JSONContent {
  return {
    type: "tableRow",
    attrs: {
      id: row.id,
      isHeader: row.isHeader,
      heightTwips: row.heightTwips,
    },
    content: row.cells.map(tableCellToTipTap),
  };
}

function tableToTipTap(block: TableBlock): JSONContent {
  return {
    type: "table",
    attrs: {
      id: block.id,
      bidiVisual: block.props.bidiVisual,
      alignment: block.props.alignment,
      columnWidthsTwips: [...block.props.columnWidthsTwips],
      borders: block.props.borders,
    },
    content: block.rows.map(tableRowToTipTap),
  };
}

export function blockToTipTap(block: BlockNode): JSONContent {
  switch (block.type) {
    case "paragraph":
      return paragraphToTipTap(block);
    case "heading":
      return headingToTipTap(block);
    case "list":
      return listToTipTap(block);
    case "table":
      return tableToTipTap(block);
  }
}

/**
 * Pure lossless transformer converting a canonical `KaghazDocument` AST into a
 * TipTap `JSONContent` document tree.
 */
export function astToTipTap(document: KaghazDocument): JSONContent {
  const content: JSONContent[] = [];

  document.sections.forEach((section, index) => {
    if (index > 0) {
      content.push({
        type: "sectionBreak",
        attrs: {
          sectionId: section.id,
          pageSetup: section.pageSetup,
        },
      });
    }

    for (const block of section.blocks) {
      content.push(blockToTipTap(block));
    }
  });

  if (content.length === 0) {
    content.push({ type: "paragraph" });
  }

  return {
    type: "doc",
    content,
  };
}
