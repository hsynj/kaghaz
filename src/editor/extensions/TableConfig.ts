import { mergeAttributes } from "@tiptap/core";
import { Table } from "@tiptap/extension-table";
import { TableCell } from "@tiptap/extension-table-cell";
import { TableHeader } from "@tiptap/extension-table-header";
import { TableRow } from "@tiptap/extension-table-row";
import { twipsToPx } from "../../bridge/units";
import type {
  BorderSpec,
  CellBorders,
  CellPadding,
  HexColor,
  TableBorders,
  TextAlignment,
  VerticalAlignment,
} from "../../types/ast";

export type TableStylePreset =
  | "grid"
  | "striped"
  | "modern-blue"
  | "dark-header"
  | "minimal";

function parseTableStylePreset(value: unknown): TableStylePreset {
  if (
    value === "striped" ||
    value === "modern-blue" ||
    value === "dark-header" ||
    value === "minimal" ||
    value === "grid"
  ) {
    return value;
  }
  return "grid";
}

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    kaghazTable: {
      setTableBidiVisual: (bidiVisual: boolean) => ReturnType;
      setTableStyle: (tableStyle: TableStylePreset) => ReturnType;
    };
  }
}

function formatBorderCss(spec: BorderSpec | undefined): string | null {
  if (!spec || spec.style === "none") {
    return null;
  }
  const widthPt = Math.max(0.5, spec.sizeEighthPt / 8);
  const styleMap: Record<Exclude<BorderSpec["style"], "none">, string> = {
    single: "solid",
    double: "double",
    dashed: "dashed",
    dotted: "dotted",
  };
  return `${widthPt}pt ${styleMap[spec.style]} ${spec.color}`;
}

function buildCellInlineStyle(attrs: Record<string, unknown>): string {
  const styles: string[] = [];

  const backgroundColor = attrs.backgroundColor as HexColor | undefined;
  if (backgroundColor) {
    styles.push(`background-color: ${backgroundColor}`);
  }

  const verticalAlign = attrs.verticalAlign as VerticalAlignment | undefined;
  if (verticalAlign) {
    const map: Record<VerticalAlignment, string> = {
      top: "top",
      center: "middle",
      bottom: "bottom",
    };
    styles.push(`vertical-align: ${map[verticalAlign]}`);
  }

  const widthTwips = attrs.widthTwips as number | undefined;
  if (typeof widthTwips === "number" && widthTwips > 0) {
    styles.push(`width: ${Number(twipsToPx(widthTwips).toFixed(2))}px`);
  }

  const padding = attrs.paddingTwips as CellPadding | undefined;
  if (padding) {
    styles.push(
      `padding: ${Number(twipsToPx(padding.topTwips).toFixed(2))}px ${Number(
        twipsToPx(padding.rightTwips).toFixed(2),
      )}px ${Number(twipsToPx(padding.bottomTwips).toFixed(2))}px ${Number(
        twipsToPx(padding.leftTwips).toFixed(2),
      )}px`,
    );
  }

  const borders = attrs.borders as CellBorders | undefined;
  if (borders) {
    const top = formatBorderCss(borders.top);
    const right = formatBorderCss(borders.right);
    const bottom = formatBorderCss(borders.bottom);
    const left = formatBorderCss(borders.left);
    if (top) styles.push(`border-top: ${top}`);
    if (right) styles.push(`border-right: ${right}`);
    if (bottom) styles.push(`border-bottom: ${bottom}`);
    if (left) styles.push(`border-left: ${left}`);
  }

  return styles.join("; ");
}

export const KaghazTable = Table.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      id: {
        default: null as string | null,
        rendered: false,
      },
      bidiVisual: {
        default: false,
        parseHTML: (element: HTMLElement) =>
          element.getAttribute("data-bidi-visual") === "true" ||
          element.getAttribute("dir") === "rtl",
        renderHTML: (attributes: Record<string, unknown>) =>
          attributes.bidiVisual === true
            ? { "data-bidi-visual": "true", dir: "rtl" }
            : { "data-bidi-visual": "false" },
      },
      alignment: {
        default: "start" as TextAlignment,
        rendered: false,
      },
      columnWidthsTwips: {
        default: [] as number[],
        rendered: false,
      },
      borders: {
        default: undefined as TableBorders | undefined,
        rendered: false,
      },
      tableStyle: {
        default: "grid" as TableStylePreset,
        parseHTML: (element: HTMLElement): TableStylePreset =>
          parseTableStylePreset(element.getAttribute("data-table-style")),
        renderHTML: (attributes: Record<string, unknown>) => ({
          "data-table-style": parseTableStylePreset(attributes.tableStyle),
        }),
      },
    };
  },

  addCommands() {
    return {
      ...this.parent?.(),
      setTableBidiVisual:
        (bidiVisual: boolean) =>
        ({ commands }) =>
          commands.updateAttributes(this.name, { bidiVisual }),
      setTableStyle:
        (tableStyle: TableStylePreset) =>
        ({ commands }) =>
          commands.updateAttributes(this.name, {
            tableStyle: parseTableStylePreset(tableStyle),
          }),
    };
  },
}).configure({
  resizable: false,
});

export const KaghazTableRow = TableRow.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      id: {
        default: null as string | null,
        rendered: false,
      },
      isHeader: {
        default: false,
        rendered: false,
      },
      heightTwips: {
        default: undefined as number | undefined,
        rendered: false,
      },
    };
  },

  renderHTML({ node, HTMLAttributes }) {
    const heightTwips = node.attrs.heightTwips as number | undefined;
    const style =
      typeof heightTwips === "number" && heightTwips > 0
        ? `height: ${Number(twipsToPx(heightTwips).toFixed(2))}px`
        : undefined;
    return [
      "tr",
      mergeAttributes(
        this.options.HTMLAttributes,
        HTMLAttributes,
        style ? { style } : {},
      ),
      0,
    ];
  },
});

function sharedCellAttributes(isHeaderDefault: boolean) {
  return {
    id: {
      default: null as string | null,
      rendered: false,
    },
    isHeader: {
      default: isHeaderDefault,
      rendered: false,
    },
    widthTwips: {
      default: undefined as number | undefined,
      rendered: false,
    },
    verticalAlign: {
      default: undefined as VerticalAlignment | undefined,
      rendered: false,
    },
    backgroundColor: {
      default: undefined as HexColor | undefined,
      rendered: false,
    },
    borders: {
      default: undefined as CellBorders | undefined,
      rendered: false,
    },
    paddingTwips: {
      default: undefined as CellPadding | undefined,
      rendered: false,
    },
  };
}

export const KaghazTableCell = TableCell.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      ...sharedCellAttributes(false),
    };
  },

  renderHTML({ node, HTMLAttributes }) {
    const inlineStyle = buildCellInlineStyle(node.attrs);
    return [
      "td",
      mergeAttributes(
        this.options.HTMLAttributes,
        HTMLAttributes,
        inlineStyle ? { style: inlineStyle } : {},
      ),
      0,
    ];
  },
});

export const KaghazTableHeader = TableHeader.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      ...sharedCellAttributes(true),
    };
  },

  renderHTML({ node, HTMLAttributes }) {
    const inlineStyle = buildCellInlineStyle(node.attrs);
    return [
      "th",
      mergeAttributes(
        this.options.HTMLAttributes,
        HTMLAttributes,
        inlineStyle ? { style: inlineStyle } : {},
      ),
      0,
    ];
  },
});
