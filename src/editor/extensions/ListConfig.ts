import { mergeAttributes } from "@tiptap/core";
import { BulletList, ListItem, OrderedList } from "@tiptap/extension-list";
import type {
  ListNumberFormat,
  ParagraphIndent,
  ParagraphSpacing,
  TextAlignment,
} from "../../types/ast";
import {
  createDefaultParagraphIndent,
  createDefaultParagraphSpacing,
} from "./ParagraphLayout";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    kaghazOrderedList: {
      setOrderedListFormat: (numberFormat: ListNumberFormat) => ReturnType;
    };
  }
}

export const KaghazBulletList = BulletList.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      id: {
        default: null as string | null,
        rendered: false,
      },
      listId: {
        default: null as string | null,
        rendered: false,
      },
    };
  },
});

export const KaghazOrderedList = OrderedList.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      id: {
        default: null as string | null,
        rendered: false,
      },
      listId: {
        default: null as string | null,
        rendered: false,
      },
      numberFormat: {
        default: "decimal" as ListNumberFormat,
        parseHTML: (element: HTMLElement): ListNumberFormat => {
          const val = element.getAttribute("data-number-format");
          if (
            val === "decimal" ||
            val === "persian" ||
            val === "lowerLetter" ||
            val === "upperLetter" ||
            val === "lowerRoman" ||
            val === "upperRoman"
          ) {
            return val;
          }
          return "decimal";
        },
        renderHTML: (attributes: Record<string, unknown>) => ({
          "data-number-format":
            (attributes.numberFormat as ListNumberFormat | undefined) ??
            "decimal",
        }),
      },
    };
  },

  renderHTML({ HTMLAttributes }) {
    return [
      "ol",
      mergeAttributes(this.options.HTMLAttributes, HTMLAttributes),
      0,
    ];
  },

  addCommands() {
    return {
      ...this.parent?.(),
      setOrderedListFormat:
        (numberFormat: ListNumberFormat) =>
        ({ editor, chain }) => {
          if (editor.isActive("orderedList")) {
            return chain()
              .updateAttributes("orderedList", { numberFormat })
              .run();
          }
          return chain()
            .toggleOrderedList()
            .updateAttributes("orderedList", { numberFormat })
            .run();
        },
    };
  },
});

export const KaghazListItem = ListItem.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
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
        default: createDefaultParagraphSpacing() as ParagraphSpacing,
        rendered: false,
        keepOnSplit: true,
      },
      indent: {
        default: createDefaultParagraphIndent() as ParagraphIndent,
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
  },
});
