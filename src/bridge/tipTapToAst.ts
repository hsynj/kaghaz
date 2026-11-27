import type { JSONContent } from "@tiptap/core";
import {
  createDefaultParagraphIndent,
  createDefaultParagraphSpacing,
} from "../editor/extensions/ParagraphLayout";
import { createDefaultPageSetup } from "../store/documentStore";
import {
  KAGHAZ_SCHEMA_VERSION,
  type BlockNode,
  type CellBorders,
  type CellPadding,
  type HeadingBlock,
  type HeadingLevel,
  type HyperlinkInline,
  type InlineNode,
  type KaghazDocument,
  type LineSpacing,
  type ListBlock,
  type ListItem,
  type ListNumberFormat,
  type PageSetup,
  type ParagraphBlock,
  type ParagraphIndent,
  type ParagraphSpacing,
  type ParagraphStyle,
  type ScriptPosition,
  type Section,
  type TableBlock,
  type TableBorders,
  type TableCell,
  type TableRow,
  type TextAlignment,
  type TextDirection,
  type TextRunData,
  type TextRunStyle,
  type UnderlineStyle,
  type VerticalAlignment,
} from "../types/ast";

type TipTapMark = NonNullable<JSONContent["marks"]>[number];

interface IdGenerator {
  nextBlockId: () => string;
  nextListId: () => string;
}

function createIdGenerator(): IdGenerator {
  let blockCounter = 0;
  let listCounter = 0;
  return {
    nextBlockId: () => {
      blockCounter += 1;
      return `blk-${blockCounter}`;
    },
    nextListId: () => {
      listCounter += 1;
      return `list-${listCounter}`;
    },
  };
}

function inferMimeFromDataUri(uri: string): string {
  const match = /^data:(image\/[a-zA-Z0-9.+-]+);base64,/i.exec(uri);
  return match ? match[1].toLowerCase() : "image/png";
}

function readOptionalString(
  attrs: Record<string, unknown> | undefined,
  key: string,
): string | undefined {
  const val = attrs?.[key];
  return typeof val === "string" && val.length > 0 ? val : undefined;
}

function readDirection(
  value: unknown,
  fallback: TextDirection = "auto",
): TextDirection {
  if (value === "ltr" || value === "rtl" || value === "auto") {
    return value;
  }
  return fallback;
}

function readAlignment(
  value: unknown,
  fallback: TextAlignment = "start",
): TextAlignment {
  if (
    value === "start" ||
    value === "center" ||
    value === "end" ||
    value === "left" ||
    value === "right" ||
    value === "justify"
  ) {
    return value;
  }
  return fallback;
}

function readSpacing(value: unknown): ParagraphSpacing {
  const defaults = createDefaultParagraphSpacing();
  if (!value || typeof value !== "object") {
    return defaults;
  }
  const obj = value as Record<string, unknown>;
  const beforeTwips =
    typeof obj.beforeTwips === "number" ? obj.beforeTwips : defaults.beforeTwips;
  const afterTwips =
    typeof obj.afterTwips === "number" ? obj.afterTwips : defaults.afterTwips;

  let line: LineSpacing = defaults.line;
  if (obj.line && typeof obj.line === "object") {
    const lineObj = obj.line as Record<string, unknown>;
    if (lineObj.mode === "multiple" && typeof lineObj.factor === "number") {
      line = { mode: "multiple", factor: lineObj.factor };
    } else if (lineObj.mode === "exact" && typeof lineObj.twips === "number") {
      line = { mode: "exact", twips: lineObj.twips };
    } else if (lineObj.mode === "atLeast" && typeof lineObj.twips === "number") {
      line = { mode: "atLeast", twips: lineObj.twips };
    }
  }

  return { beforeTwips, afterTwips, line };
}

function readIndent(value: unknown): ParagraphIndent {
  const defaults = createDefaultParagraphIndent();
  if (!value || typeof value !== "object") {
    return defaults;
  }
  const obj = value as Record<string, unknown>;
  return {
    startTwips:
      typeof obj.startTwips === "number" ? obj.startTwips : defaults.startTwips,
    endTwips:
      typeof obj.endTwips === "number" ? obj.endTwips : defaults.endTwips,
    firstLineTwips:
      typeof obj.firstLineTwips === "number"
        ? obj.firstLineTwips
        : defaults.firstLineTwips,
  };
}

function attrsToParagraphStyle(
  attrs: Record<string, unknown> | undefined,
): ParagraphStyle {
  const style: ParagraphStyle = {
    direction: readDirection(attrs?.dir, "auto"),
    alignment: readAlignment(attrs?.alignment, "start"),
    spacing: readSpacing(attrs?.spacing),
    indent: readIndent(attrs?.indent),
  };

  if (attrs?.keepNext === true) {
    style.keepNext = true;
  }
  if (attrs?.keepLines === true) {
    style.keepLines = true;
  }
  if (attrs?.pageBreakBefore === true) {
    style.pageBreakBefore = true;
  }

  return style;
}

function marksToTextRunStyle(marks: TipTapMark[] | undefined): TextRunStyle {
  const style: TextRunStyle = {};
  if (!marks || marks.length === 0) {
    return style;
  }

  for (const mark of marks) {
    if (mark.type === "bold") {
      style.bold = true;
    } else if (mark.type === "italic") {
      style.italic = true;
    } else if (mark.type === "strike") {
      style.strikethrough = true;
    } else if (mark.type === "underline") {
      const val = mark.attrs?.underlineStyle;
      if (
        val === "none" ||
        val === "single" ||
        val === "double" ||
        val === "dotted" ||
        val === "wave"
      ) {
        style.underline = val as UnderlineStyle;
      } else {
        style.underline = "single";
      }
    } else if (mark.type === "scriptPosition") {
      const val = mark.attrs?.script;
      if (val === "superscript" || val === "subscript" || val === "normal") {
        style.script = val as ScriptPosition;
      }
    } else if (mark.type === "textStyle" && mark.attrs) {
      const attrs = mark.attrs as Record<string, unknown>;
      const fontFamily = readOptionalString(attrs, "fontFamily");
      const csFontFamily = readOptionalString(attrs, "csFontFamily");
      const color = readOptionalString(attrs, "color");
      const backgroundColor = readOptionalString(attrs, "backgroundColor");
      const fontSizePt = attrs.fontSizePt;
      const direction = attrs.direction;

      if (fontFamily) style.fontFamily = fontFamily;
      if (csFontFamily) style.csFontFamily = csFontFamily;
      if (typeof fontSizePt === "number" && fontSizePt > 0) {
        style.fontSizePt = fontSizePt;
      }
      if (color) style.color = color;
      if (backgroundColor) style.backgroundColor = backgroundColor;
      if (direction === "ltr" || direction === "rtl" || direction === "auto") {
        style.direction = direction;
      }
    }
  }

  return style;
}

export function tipTapContentToInlines(
  content: JSONContent[] | undefined,
): InlineNode[] {
  if (!content || content.length === 0) {
    return [];
  }

  const inlines: InlineNode[] = [];

  for (const node of content) {
    if (node.type === "hardBreak") {
      inlines.push({ type: "hardBreak" });
      continue;
    }
    if (node.type === "tab") {
      inlines.push({ type: "tab" });
      continue;
    }
    if (node.type === "image") {
      const attrs = node.attrs as Record<string, unknown> | undefined;
      const src = readOptionalString(attrs, "src");
      if (src) {
        const mimeType = readOptionalString(attrs, "mimeType") ?? inferMimeFromDataUri(src);
        const widthTwips =
          typeof attrs?.widthTwips === "number" && attrs.widthTwips > 0
            ? Math.round(attrs.widthTwips)
            : undefined;
        const heightTwips =
          typeof attrs?.heightTwips === "number" && attrs.heightTwips > 0
            ? Math.round(attrs.heightTwips)
            : undefined;
        const alt = readOptionalString(attrs, "alt");
        inlines.push({
          type: "image",
          dataUri: src,
          mimeType,
          ...(widthTwips !== undefined ? { widthTwips } : {}),
          ...(heightTwips !== undefined ? { heightTwips } : {}),
          ...(alt !== undefined ? { alt } : {}),
        });
      }
      continue;
    }
    if (node.type === "text" && typeof node.text === "string" && node.text.length > 0) {
      const linkMark = node.marks?.find((m) => m.type === "link");
      const runStyle = marksToTextRunStyle(node.marks);

      if (linkMark) {
        const href = String(linkMark.attrs?.href ?? "");
        const tooltip = readOptionalString(
          linkMark.attrs as Record<string, unknown> | undefined,
          "tooltip",
        );
        const runData: TextRunData = { text: node.text, style: runStyle };

        const lastInline = inlines[inlines.length - 1];
        if (
          lastInline &&
          lastInline.type === "hyperlink" &&
          lastInline.href === href &&
          lastInline.tooltip === tooltip
        ) {
          lastInline.runs.push(runData);
        } else {
          const hyperlink: HyperlinkInline = {
            type: "hyperlink",
            href,
            ...(tooltip ? { tooltip } : {}),
            runs: [runData],
          };
          inlines.push(hyperlink);
        }
      } else {
        inlines.push({
          type: "text",
          text: node.text,
          style: runStyle,
        });
      }
    }
  }

  return inlines;
}

function tipTapToParagraphBlock(
  node: JSONContent,
  ids: IdGenerator,
): ParagraphBlock {
  const attrs = node.attrs as Record<string, unknown> | undefined;
  return {
    type: "paragraph",
    id: readOptionalString(attrs, "id") ?? ids.nextBlockId(),
    style: attrsToParagraphStyle(attrs),
    inlines: tipTapContentToInlines(node.content),
  };
}

function tipTapToHeadingBlock(
  node: JSONContent,
  ids: IdGenerator,
): HeadingBlock {
  const attrs = node.attrs as Record<string, unknown> | undefined;
  const rawLevel = attrs?.level;
  const level: HeadingLevel =
    rawLevel === 1 ||
    rawLevel === 2 ||
    rawLevel === 3 ||
    rawLevel === 4 ||
    rawLevel === 5 ||
    rawLevel === 6
      ? rawLevel
      : 1;

  return {
    type: "heading",
    id: readOptionalString(attrs, "id") ?? ids.nextBlockId(),
    level,
    style: attrsToParagraphStyle(attrs),
    inlines: tipTapContentToInlines(node.content),
  };
}

function readListNumberFormat(value: unknown): ListNumberFormat {
  if (
    value === "decimal" ||
    value === "persian" ||
    value === "lowerLetter" ||
    value === "upperLetter" ||
    value === "lowerRoman" ||
    value === "upperRoman"
  ) {
    return value;
  }
  return "decimal";
}

function tipTapToListItem(node: JSONContent, ids: IdGenerator): ListItem {
  const itemAttrs = node.attrs as Record<string, unknown> | undefined;
  const childrenNodes = node.content ?? [];

  const firstParagraph = childrenNodes.find(
    (child) => child.type === "paragraph" || child.type === "heading",
  );
  const paragraphAttrs = firstParagraph?.attrs as
    | Record<string, unknown>
    | undefined;

  const mergedAttrs: Record<string, unknown> = {
    ...itemAttrs,
    ...paragraphAttrs,
  };

  const id =
    readOptionalString(paragraphAttrs, "id") ??
    readOptionalString(itemAttrs, "id") ??
    ids.nextBlockId();

  const nestedLists: ListBlock[] = [];
  for (const child of childrenNodes) {
    if (child.type === "bulletList" || child.type === "orderedList") {
      nestedLists.push(tipTapToListBlock(child, ids));
    }
  }

  return {
    id,
    paragraphStyle: attrsToParagraphStyle(mergedAttrs),
    inlines: tipTapContentToInlines(firstParagraph?.content),
    children: nestedLists,
  };
}

function tipTapToListBlock(node: JSONContent, ids: IdGenerator): ListBlock {
  const attrs = node.attrs as Record<string, unknown> | undefined;
  const isOrdered = node.type === "orderedList";
  const items = (node.content ?? [])
    .filter((child) => child.type === "listItem")
    .map((child) => tipTapToListItem(child, ids));

  const base: ListBlock = {
    type: "list",
    id: readOptionalString(attrs, "id") ?? ids.nextBlockId(),
    listId: readOptionalString(attrs, "listId") ?? ids.nextListId(),
    kind: isOrdered ? "ordered" : "bullet",
    direction: readDirection(attrs?.dir, "auto"),
    items,
  };

  if (isOrdered) {
    base.numberFormat = readListNumberFormat(attrs?.numberFormat);
    base.startIndex = typeof attrs?.start === "number" ? attrs.start : 1;
  }

  return base;
}

function tipTapToTableCell(
  node: JSONContent,
  ids: IdGenerator,
): TableCell {
  const attrs = node.attrs as Record<string, unknown> | undefined;
  const blocks: BlockNode[] = [];
  for (const child of node.content ?? []) {
    const block = tipTapNodeToBlock(child, ids);
    if (block) {
      blocks.push(block);
    }
  }

  if (blocks.length === 0) {
    blocks.push({
      type: "paragraph",
      id: ids.nextBlockId(),
      style: attrsToParagraphStyle(undefined),
      inlines: [],
    });
  }

  const isHeader = node.type === "tableHeader" || attrs?.isHeader === true;
  const colSpan =
    typeof attrs?.colspan === "number" && attrs.colspan >= 1 ? attrs.colspan : 1;
  const rowSpan =
    typeof attrs?.rowspan === "number" && attrs.rowspan >= 1 ? attrs.rowspan : 1;

  const cell: TableCell = {
    id: readOptionalString(attrs, "id") ?? ids.nextBlockId(),
    isHeader,
    colSpan,
    rowSpan,
    blocks,
  };

  if (typeof attrs?.widthTwips === "number") {
    cell.widthTwips = attrs.widthTwips;
  }
  const verticalAlign = attrs?.verticalAlign;
  if (
    verticalAlign === "top" ||
    verticalAlign === "center" ||
    verticalAlign === "bottom"
  ) {
    cell.verticalAlign = verticalAlign as VerticalAlignment;
  }
  const backgroundColor = readOptionalString(attrs, "backgroundColor");
  if (backgroundColor) {
    cell.backgroundColor = backgroundColor;
  }
  if (attrs?.borders && typeof attrs.borders === "object") {
    cell.borders = attrs.borders as CellBorders;
  }
  if (attrs?.paddingTwips && typeof attrs.paddingTwips === "object") {
    cell.paddingTwips = attrs.paddingTwips as CellPadding;
  }

  return cell;
}

function tipTapToTableRow(node: JSONContent, ids: IdGenerator): TableRow {
  const attrs = node.attrs as Record<string, unknown> | undefined;
  const cells = (node.content ?? [])
    .filter(
      (child) => child.type === "tableCell" || child.type === "tableHeader",
    )
    .map((child) => tipTapToTableCell(child, ids));

  const row: TableRow = {
    id: readOptionalString(attrs, "id") ?? ids.nextBlockId(),
    isHeader: attrs?.isHeader === true,
    cells,
  };

  if (typeof attrs?.heightTwips === "number") {
    row.heightTwips = attrs.heightTwips;
  }

  return row;
}

function tipTapToTableBlock(node: JSONContent, ids: IdGenerator): TableBlock {
  const attrs = node.attrs as Record<string, unknown> | undefined;
  const rows = (node.content ?? [])
    .filter((child) => child.type === "tableRow")
    .map((child) => tipTapToTableRow(child, ids));

  const rawColWidths = attrs?.columnWidthsTwips;
  let columnWidthsTwips: number[] = [];
  if (Array.isArray(rawColWidths)) {
    columnWidthsTwips = rawColWidths.filter(
      (w): w is number => typeof w === "number" && w > 0,
    );
  }
  if (columnWidthsTwips.length === 0 && rows.length > 0) {
    const colCount = rows[0].cells.reduce((sum, c) => sum + c.colSpan, 0);
    if (colCount > 0) {
      const defaultWidth = Math.floor(9026 / colCount);
      columnWidthsTwips = Array.from({ length: colCount }, () => defaultWidth);
    }
  }

  const block: TableBlock = {
    type: "table",
    id: readOptionalString(attrs, "id") ?? ids.nextBlockId(),
    props: {
      bidiVisual: attrs?.bidiVisual === true,
      alignment: readAlignment(attrs?.alignment, "start"),
      columnWidthsTwips,
      ...(attrs?.borders && typeof attrs.borders === "object"
        ? { borders: attrs.borders as TableBorders }
        : {}),
    },
    rows,
  };

  return block;
}

export function tipTapNodeToBlock(
  node: JSONContent,
  ids: IdGenerator = createIdGenerator(),
): BlockNode | null {
  switch (node.type) {
    case "paragraph":
      return tipTapToParagraphBlock(node, ids);
    case "heading":
      return tipTapToHeadingBlock(node, ids);
    case "bulletList":
    case "orderedList":
      return tipTapToListBlock(node, ids);
    case "table":
      return tipTapToTableBlock(node, ids);
    default:
      return null;
  }
}

/**
 * Pure lossless transformer converting a TipTap `JSONContent` tree back into a
 * canonical `KaghazDocument`, preserving document metadata and section `PageSetup`.
 */
export function tipTapToAst(
  tipTapDoc: JSONContent,
  baseDocument: KaghazDocument,
): KaghazDocument {
  const ids = createIdGenerator();
  const nodes = tipTapDoc.content ?? [];

  const sections: Section[] = [];
  let currentSectionIndex = 0;
  let currentSectionId = baseDocument.sections[0]?.id ?? "sec-1";
  let currentPageSetup: PageSetup =
    baseDocument.sections[0]?.pageSetup ?? createDefaultPageSetup();
  let currentBlocks: BlockNode[] = [];

  for (const node of nodes) {
    if (node.type === "sectionBreak") {
      sections.push({
        id: currentSectionId,
        pageSetup: currentPageSetup,
        blocks: currentBlocks,
      });

      currentSectionIndex += 1;
      const attrs = node.attrs as Record<string, unknown> | undefined;
      const baseSec = baseDocument.sections[currentSectionIndex];
      currentSectionId =
        readOptionalString(attrs, "sectionId") ??
        baseSec?.id ??
        `sec-${currentSectionIndex + 1}`;
      currentPageSetup =
        (attrs?.pageSetup as PageSetup | null | undefined) ??
        baseSec?.pageSetup ??
        createDefaultPageSetup();
      currentBlocks = [];
      continue;
    }

    const block = tipTapNodeToBlock(node, ids);
    if (block) {
      currentBlocks.push(block);
    }
  }

  sections.push({
    id: currentSectionId,
    pageSetup: currentPageSetup,
    blocks: currentBlocks,
  });

  if (sections.length === 0) {
    sections.push({
      id: "sec-1",
      pageSetup: createDefaultPageSetup(),
      blocks: [],
    });
  }

  return {
    schemaVersion: baseDocument.schemaVersion || KAGHAZ_SCHEMA_VERSION,
    metadata: { ...baseDocument.metadata },
    sections,
  };
}
