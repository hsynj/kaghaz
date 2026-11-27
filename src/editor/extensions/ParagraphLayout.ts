import { mergeAttributes } from "@tiptap/core";
import Heading from "@tiptap/extension-heading";
import Paragraph from "@tiptap/extension-paragraph";
import { twipsToPx } from "../../bridge/units";
import type {
  LineSpacing,
  ParagraphIndent,
  ParagraphSpacing,
  TextAlignment,
} from "../../types/ast";

export function createDefaultParagraphSpacing(): ParagraphSpacing {
  return {
    beforeTwips: 0,
    afterTwips: 160,
    line: { mode: "multiple", factor: 1.15 },
  };
}

export function createDefaultParagraphIndent(): ParagraphIndent {
  return {
    startTwips: 0,
    endTwips: 0,
    firstLineTwips: 0,
  };
}

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    paragraphLayout: {
      setTextAlignment: (alignment: TextAlignment) => ReturnType;
      setLineSpacing: (line: LineSpacing) => ReturnType;
      setParagraphSpacing: (spacing: Partial<ParagraphSpacing>) => ReturnType;
      setParagraphIndent: (indent: Partial<ParagraphIndent>) => ReturnType;
      togglePageBreakBefore: () => ReturnType;
    };
  }
}

function formatPx(twips: number): string {
  return `${Number(twipsToPx(twips).toFixed(4))}px`;
}

function buildParagraphInlineStyle(attrs: Record<string, unknown>): string {
  const styles: string[] = [];

  const alignment = attrs.alignment as TextAlignment | undefined;
  if (alignment) {
    styles.push(`text-align: ${alignment}`);
  }

  const spacing = attrs.spacing as ParagraphSpacing | undefined;
  if (spacing) {
    styles.push(`margin-top: ${formatPx(spacing.beforeTwips)}`);
    styles.push(`margin-bottom: ${formatPx(spacing.afterTwips)}`);

    if (spacing.line.mode === "multiple") {
      styles.push(`line-height: ${spacing.line.factor}`);
    } else {
      styles.push(`line-height: ${formatPx(spacing.line.twips)}`);
    }
  }

  const indent = attrs.indent as ParagraphIndent | undefined;
  if (indent) {
    if (indent.startTwips !== 0) {
      styles.push(`padding-inline-start: ${formatPx(indent.startTwips)}`);
    }
    if (indent.endTwips !== 0) {
      styles.push(`padding-inline-end: ${formatPx(indent.endTwips)}`);
    }
    if (indent.firstLineTwips !== 0) {
      styles.push(`text-indent: ${formatPx(indent.firstLineTwips)}`);
    }
  }

  if (attrs.pageBreakBefore === true) {
    styles.push("break-before: page");
  }

  return styles.join("; ");
}

function sharedParagraphAttributes() {
  return {
    id: {
      default: null as string | null,
      rendered: false,
      keepOnSplit: false,
    },
    alignment: {
      default: "start" as TextAlignment,
      rendered: false,
      keepOnSplit: true,
    },
    spacing: {
      default: createDefaultParagraphSpacing(),
      rendered: false,
      keepOnSplit: true,
    },
    indent: {
      default: createDefaultParagraphIndent(),
      rendered: false,
      keepOnSplit: true,
    },
    keepNext: {
      default: undefined as boolean | undefined,
      rendered: false,
      keepOnSplit: false,
    },
    keepLines: {
      default: undefined as boolean | undefined,
      rendered: false,
      keepOnSplit: false,
    },
    pageBreakBefore: {
      default: undefined as boolean | undefined,
      rendered: false,
      keepOnSplit: false,
    },
  };
}

export const KaghazParagraph = Paragraph.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      ...sharedParagraphAttributes(),
    };
  },

  renderHTML({ node, HTMLAttributes }) {
    const inlineStyle = buildParagraphInlineStyle(node.attrs);
    const mergedAttrs = mergeAttributes(
      this.options.HTMLAttributes,
      HTMLAttributes,
      inlineStyle ? { style: inlineStyle } : {},
      node.attrs.pageBreakBefore ? { "data-page-break-before": "true" } : {},
    );
    return ["p", mergedAttrs, 0];
  },

  addCommands() {
    return {
      ...this.parent?.(),
      setTextAlignment:
        (alignment: TextAlignment) =>
        ({ state, tr, dispatch }) => {
          const { from, to } = state.selection;
          let updated = false;
          state.doc.nodesBetween(from, to, (node, pos) => {
            if (node.type.name === "paragraph" || node.type.name === "heading") {
              tr.setNodeMarkup(pos, undefined, {
                ...node.attrs,
                alignment,
              });
              updated = true;
            }
            return true;
          });
          if (updated && dispatch) {
            dispatch(tr);
          }
          return updated;
        },

      setLineSpacing:
        (line: LineSpacing) =>
        ({ state, tr, dispatch }) => {
          const { from, to } = state.selection;
          let updated = false;
          state.doc.nodesBetween(from, to, (node, pos) => {
            if (node.type.name === "paragraph" || node.type.name === "heading") {
              const prevSpacing =
                (node.attrs.spacing as ParagraphSpacing | undefined) ??
                createDefaultParagraphSpacing();
              tr.setNodeMarkup(pos, undefined, {
                ...node.attrs,
                spacing: {
                  ...prevSpacing,
                  line,
                },
              });
              updated = true;
            }
            return true;
          });
          if (updated && dispatch) {
            dispatch(tr);
          }
          return updated;
        },

      setParagraphSpacing:
        (partialSpacing: Partial<ParagraphSpacing>) =>
        ({ state, tr, dispatch }) => {
          const { from, to } = state.selection;
          let updated = false;
          state.doc.nodesBetween(from, to, (node, pos) => {
            if (node.type.name === "paragraph" || node.type.name === "heading") {
              const prevSpacing =
                (node.attrs.spacing as ParagraphSpacing | undefined) ??
                createDefaultParagraphSpacing();
              tr.setNodeMarkup(pos, undefined, {
                ...node.attrs,
                spacing: {
                  ...prevSpacing,
                  ...partialSpacing,
                },
              });
              updated = true;
            }
            return true;
          });
          if (updated && dispatch) {
            dispatch(tr);
          }
          return updated;
        },

      setParagraphIndent:
        (partialIndent: Partial<ParagraphIndent>) =>
        ({ state, tr, dispatch }) => {
          const { from, to } = state.selection;
          let updated = false;
          state.doc.nodesBetween(from, to, (node, pos) => {
            if (node.type.name === "paragraph" || node.type.name === "heading") {
              const prevIndent =
                (node.attrs.indent as ParagraphIndent | undefined) ??
                createDefaultParagraphIndent();
              tr.setNodeMarkup(pos, undefined, {
                ...node.attrs,
                indent: {
                  ...prevIndent,
                  ...partialIndent,
                },
              });
              updated = true;
            }
            return true;
          });
          if (updated && dispatch) {
            dispatch(tr);
          }
          return updated;
        },

      togglePageBreakBefore:
        () =>
        ({ state, tr, dispatch }) => {
          const { from, to } = state.selection;
          let updated = false;
          state.doc.nodesBetween(from, to, (node, pos) => {
            if (node.type.name === "paragraph" || node.type.name === "heading") {
              const current = node.attrs.pageBreakBefore === true;
              tr.setNodeMarkup(pos, undefined, {
                ...node.attrs,
                pageBreakBefore: current ? undefined : true,
              });
              updated = true;
            }
            return true;
          });
          if (updated && dispatch) {
            dispatch(tr);
          }
          return updated;
        },
    };
  },
});

export const KaghazHeading = Heading.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      ...sharedParagraphAttributes(),
    };
  },

  renderHTML({ node, HTMLAttributes }) {
    const hasLevel = this.options.levels.includes(node.attrs.level as 1 | 2 | 3 | 4 | 5 | 6);
    const level = hasLevel ? (node.attrs.level as number) : this.options.levels[0];
    const inlineStyle = buildParagraphInlineStyle(node.attrs);
    const mergedAttrs = mergeAttributes(
      this.options.HTMLAttributes,
      HTMLAttributes,
      inlineStyle ? { style: inlineStyle } : {},
      node.attrs.pageBreakBefore ? { "data-page-break-before": "true" } : {},
    );
    return [`h${level}`, mergedAttrs, 0];
  },
});
