import { Mark, Node, mergeAttributes } from "@tiptap/core";
import Image from "@tiptap/extension-image";
import Link from "@tiptap/extension-link";
import { TextStyle } from "@tiptap/extension-text-style";
import { Underline } from "@tiptap/extension-underline";
import { twipsToPx } from "../../bridge/units";
import type {
  HexColor,
  PageSetup,
  ScriptPosition,
  TextDirection,
  UnderlineStyle,
} from "../../types/ast";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    kaghazTextStyle: {
      setFontFamily: (fontFamily: string | null) => ReturnType;
      setCsFontFamily: (csFontFamily: string | null) => ReturnType;
      setFontPair: (
        fontFamily: string | null,
        csFontFamily: string | null,
      ) => ReturnType;
      setFontSizePt: (fontSizePt: number | null) => ReturnType;
      setTextColor: (color: HexColor | null) => ReturnType;
      unsetTextColor: () => ReturnType;
      setTextBackgroundColor: (backgroundColor: HexColor | null) => ReturnType;
      unsetTextBackgroundColor: () => ReturnType;
      setInlineDirection: (direction: TextDirection | null) => ReturnType;
    };
    kaghazUnderline: {
      setUnderlineStyle: (underlineStyle: UnderlineStyle) => ReturnType;
    };
    scriptPosition: {
      setScriptPosition: (script: ScriptPosition) => ReturnType;
      toggleSuperscript: () => ReturnType;
      toggleSubscript: () => ReturnType;
    };
    tabNode: {
      insertTab: () => ReturnType;
    };
    kaghazImage: {
      insertKaghazImage: (options: {
        src: string;
        mimeType: string;
        widthTwips?: number;
        heightTwips?: number;
        alt?: string;
      }) => ReturnType;
    };
  }
}

function quoteFontName(name: string): string {
  return /\s/.test(name) && !name.startsWith('"') && !name.startsWith("'")
    ? `"${name}"`
    : name;
}

export const KaghazTextStyle = TextStyle.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      fontFamily: {
        default: null as string | null,
        rendered: false,
      },
      csFontFamily: {
        default: null as string | null,
        rendered: false,
      },
      fontSizePt: {
        default: null as number | null,
        rendered: false,
      },
      color: {
        default: null as HexColor | null,
        rendered: false,
      },
      backgroundColor: {
        default: null as HexColor | null,
        rendered: false,
      },
      direction: {
        default: null as TextDirection | null,
        rendered: false,
      },
    };
  },

  renderHTML({ mark, HTMLAttributes }) {
    const attrs = mark.attrs as {
      fontFamily?: string | null;
      csFontFamily?: string | null;
      fontSizePt?: number | null;
      color?: HexColor | null;
      backgroundColor?: HexColor | null;
      direction?: TextDirection | null;
    };

    const styles: string[] = [];
    const fonts: string[] = [];
    if (attrs.fontFamily) {
      fonts.push(quoteFontName(attrs.fontFamily));
    }
    if (attrs.csFontFamily && attrs.csFontFamily !== attrs.fontFamily) {
      fonts.push(quoteFontName(attrs.csFontFamily));
    }
    if (fonts.length > 0) {
      styles.push(`font-family: ${fonts.join(", ")}`);
    }
    if (typeof attrs.fontSizePt === "number" && attrs.fontSizePt > 0) {
      styles.push(`font-size: ${attrs.fontSizePt}pt`);
    }
    if (attrs.color) {
      styles.push(`color: ${attrs.color}`);
    }
    if (attrs.backgroundColor) {
      styles.push(`background-color: ${attrs.backgroundColor}`);
    }

    const extraAttrs: Record<string, string> = {};
    if (attrs.direction === "ltr" || attrs.direction === "rtl") {
      extraAttrs.dir = attrs.direction;
      styles.push("unicode-bidi: isolate");
    }
    if (styles.length > 0) {
      extraAttrs.style = styles.join("; ");
    }

    return [
      "span",
      mergeAttributes(this.options.HTMLAttributes, HTMLAttributes, extraAttrs),
      0,
    ];
  },

  addCommands() {
    return {
      ...this.parent?.(),
      setFontFamily:
        (fontFamily: string | null) =>
        ({ chain }) => {
          const base = chain().setMark(this.name, { fontFamily });
          return (fontFamily === null ? base.removeEmptyTextStyle() : base).run();
        },

      setCsFontFamily:
        (csFontFamily: string | null) =>
        ({ chain }) => {
          const base = chain().setMark(this.name, { csFontFamily });
          return (csFontFamily === null ? base.removeEmptyTextStyle() : base).run();
        },

      setFontPair:
        (fontFamily: string | null, csFontFamily: string | null) =>
        ({ chain }) => {
          const base = chain().setMark(this.name, { fontFamily, csFontFamily });
          return (
            fontFamily === null && csFontFamily === null
              ? base.removeEmptyTextStyle()
              : base
          ).run();
        },

      setFontSizePt:
        (fontSizePt: number | null) =>
        ({ chain }) => {
          const base = chain().setMark(this.name, { fontSizePt });
          return (fontSizePt === null ? base.removeEmptyTextStyle() : base).run();
        },

      setTextColor:
        (color: HexColor | null) =>
        ({ chain }) => {
          const base = chain().setMark(this.name, { color });
          return (color === null ? base.removeEmptyTextStyle() : base).run();
        },

      unsetTextColor:
        () =>
        ({ chain }) =>
          chain()
            .setMark(this.name, { color: null })
            .removeEmptyTextStyle()
            .run(),

      setTextBackgroundColor:
        (backgroundColor: HexColor | null) =>
        ({ chain }) => {
          const base = chain().setMark(this.name, { backgroundColor });
          return (
            backgroundColor === null ? base.removeEmptyTextStyle() : base
          ).run();
        },

      unsetTextBackgroundColor:
        () =>
        ({ chain }) =>
          chain()
            .setMark(this.name, { backgroundColor: null })
            .removeEmptyTextStyle()
            .run(),

      setInlineDirection:
        (direction: TextDirection | null) =>
        ({ chain }) => {
          const base = chain().setMark(this.name, { direction });
          return (direction === null ? base.removeEmptyTextStyle() : base).run();
        },
    };
  },
});

export const KaghazUnderline = Underline.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      underlineStyle: {
        default: "single" as UnderlineStyle,
        parseHTML: (element: HTMLElement): UnderlineStyle => {
          const val = element.getAttribute("data-underline-style");
          if (
            val === "single" ||
            val === "double" ||
            val === "dotted" ||
            val === "wave" ||
            val === "none"
          ) {
            return val;
          }
          return "single";
        },
        renderHTML: (attributes: Record<string, unknown>) => {
          const styleVal = (attributes.underlineStyle as UnderlineStyle | undefined) ?? "single";
          if (styleVal === "none") {
            return { "data-underline-style": "none", style: "text-decoration: none" };
          }
          const cssStyle = styleVal === "wave" ? "wavy" : styleVal;
          return {
            "data-underline-style": styleVal,
            style: `text-decoration-line: underline; text-decoration-style: ${cssStyle}`,
          };
        },
      },
    };
  },

  addCommands() {
    return {
      ...this.parent?.(),
      setUnderlineStyle:
        (underlineStyle: UnderlineStyle) =>
        ({ commands }) => {
          if (underlineStyle === "none") {
            return commands.unsetUnderline();
          }
          return commands.setMark(this.name, { underlineStyle });
        },
    };
  },
});

export const ScriptPositionMark = Mark.create({
  name: "scriptPosition",

  excludes: "scriptPosition",

  addAttributes() {
    return {
      script: {
        default: "superscript" as Exclude<ScriptPosition, "normal">,
        parseHTML: (element: HTMLElement): Exclude<ScriptPosition, "normal"> =>
          element.tagName.toLowerCase() === "sub" ? "subscript" : "superscript",
        renderHTML: () => ({}),
      },
    };
  },

  parseHTML() {
    return [
      {
        tag: "sup",
        getAttrs: () => ({ script: "superscript" }),
      },
      {
        tag: "sub",
        getAttrs: () => ({ script: "subscript" }),
      },
    ];
  },

  renderHTML({ mark, HTMLAttributes }) {
    const script = (mark.attrs as { script?: Exclude<ScriptPosition, "normal"> })
      .script;
    const tag = script === "subscript" ? "sub" : "sup";
    return [tag, mergeAttributes(HTMLAttributes), 0];
  },

  addCommands() {
    return {
      setScriptPosition:
        (script: ScriptPosition) =>
        ({ commands }) => {
          if (script === "normal") {
            return commands.unsetMark(this.name);
          }
          return commands.setMark(this.name, { script });
        },
      toggleSuperscript:
        () =>
        ({ editor, commands }) => {
          if (editor.isActive(this.name, { script: "superscript" })) {
            return commands.unsetMark(this.name);
          }
          return commands.setMark(this.name, { script: "superscript" });
        },
      toggleSubscript:
        () =>
        ({ editor, commands }) => {
          if (editor.isActive(this.name, { script: "subscript" })) {
            return commands.unsetMark(this.name);
          }
          return commands.setMark(this.name, { script: "subscript" });
        },
    };
  },
});

export const KaghazLink = Link.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      tooltip: {
        default: null as string | null,
        parseHTML: (element: HTMLElement) => element.getAttribute("title"),
        renderHTML: (attributes: Record<string, unknown>) => {
          const tooltip = attributes.tooltip as string | null | undefined;
          return tooltip ? { title: tooltip } : {};
        },
      },
    };
  },
}).configure({
  openOnClick: false,
  autolink: false,
});

export const TabNode = Node.create({
  name: "tab",
  group: "inline",
  inline: true,
  atom: true,

  parseHTML() {
    return [{ tag: 'span[data-tab="true"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return [
      "span",
      mergeAttributes(HTMLAttributes, {
        class: "kaghaz-tab",
        "data-tab": "true",
      }),
      "\t",
    ];
  },

  addCommands() {
    return {
      insertTab:
        () =>
        ({ commands }) =>
          commands.insertContent({ type: this.name }),
    };
  },
});

export const SectionBreakNode = Node.create({
  name: "sectionBreak",
  group: "block",
  atom: true,
  selectable: false,

  addAttributes() {
    return {
      sectionId: {
        default: "sec-2",
        rendered: false,
      },
      pageSetup: {
        default: null as PageSetup | null,
        rendered: false,
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-section-break="true"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return [
      "div",
      mergeAttributes(HTMLAttributes, {
        class: "kaghaz-section-break",
        "data-section-break": "true",
      }),
    ];
  },
});

export const KaghazImage = Image.extend({
  inline: true,
  group: "inline",

  addAttributes() {
    return {
      ...this.parent?.(),
      mimeType: {
        default: "image/png",
        parseHTML: (element: HTMLElement) =>
          element.getAttribute("data-mime-type") ?? "image/png",
        renderHTML: (attributes: Record<string, unknown>) => ({
          "data-mime-type":
            (attributes.mimeType as string | undefined) ?? "image/png",
        }),
      },
      widthTwips: {
        default: null as number | null,
        parseHTML: (element: HTMLElement): number | null => {
          const raw = element.getAttribute("data-width-twips");
          const parsed = raw ? Number(raw) : NaN;
          return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
        },
        renderHTML: (attributes: Record<string, unknown>) => {
          const w = attributes.widthTwips;
          if (typeof w === "number" && w > 0) {
            return {
              "data-width-twips": String(w),
              width: String(Math.max(1, Math.round(twipsToPx(w)))),
            };
          }
          return {};
        },
      },
      heightTwips: {
        default: null as number | null,
        parseHTML: (element: HTMLElement): number | null => {
          const raw = element.getAttribute("data-height-twips");
          const parsed = raw ? Number(raw) : NaN;
          return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
        },
        renderHTML: (attributes: Record<string, unknown>) => {
          const h = attributes.heightTwips;
          if (typeof h === "number" && h > 0) {
            return {
              "data-height-twips": String(h),
              height: String(Math.max(1, Math.round(twipsToPx(h)))),
            };
          }
          return {};
        },
      },
    };
  },

  renderHTML({ node, HTMLAttributes }) {
    const w = node.attrs.widthTwips as number | null | undefined;
    const h = node.attrs.heightTwips as number | null | undefined;
    const wPx =
      typeof w === "number" && w > 0 ? Math.max(1, Math.round(twipsToPx(w))) : null;
    const hPx =
      typeof h === "number" && h > 0 ? Math.max(1, Math.round(twipsToPx(h))) : null;

    const inlineStyles: string[] = ["max-width: 100%"];
    if (wPx && hPx) {
      inlineStyles.push(
        `width: ${wPx}px`,
        `aspect-ratio: ${wPx} / ${hPx}`,
        "height: auto",
      );
    } else if (wPx) {
      inlineStyles.push(`width: ${wPx}px`, "height: auto");
    } else if (hPx) {
      inlineStyles.push(`height: ${hPx}px`);
    }

    return [
      "img",
      mergeAttributes(this.options.HTMLAttributes, HTMLAttributes, {
        loading: "lazy",
        decoding: "async",
        style: inlineStyles.join("; "),
      }),
    ];
  },

  addCommands() {
    return {
      ...this.parent?.(),
      insertKaghazImage:
        (options) =>
        ({ commands }) =>
          commands.insertContent({
            type: this.name,
            attrs: {
              src: options.src,
              mimeType: options.mimeType,
              widthTwips: options.widthTwips ?? null,
              heightTwips: options.heightTwips ?? null,
              alt: options.alt ?? null,
            },
          }),
    };
  },
}).configure({
  inline: true,
  allowBase64: true,
});
