import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import type { TextDirection } from "../../types/ast";
import { detectDirection, type ResolvedDirection } from "../bidi/detectDirection";

export interface TextDirectionOptions {
  types: string[];
  defaultFallback: ResolvedDirection;
}

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    textDirection: {
      /** Sets explicit paragraph/block text direction ("ltr" | "rtl" | "auto"). */
      setTextDirection: (direction: TextDirection) => ReturnType;
    };
  }
}

const autoDirectionPluginKey = new PluginKey("kaghazAutoDirection");

function buildAutoDirectionDecorations(
  doc: Parameters<typeof DecorationSet.create>[0],
  types: ReadonlySet<string>,
  fallback: ResolvedDirection,
): DecorationSet {
  const decorations: Decoration[] = [];

  doc.descendants((node, pos) => {
    if (!types.has(node.type.name)) {
      return true;
    }

    const dirAttr = node.attrs.dir as TextDirection | undefined;
    if (dirAttr === "auto" || dirAttr === undefined) {
      const resolved = detectDirection(node.textContent, fallback);
      decorations.push(
        Decoration.node(pos, pos + node.nodeSize, {
          dir: resolved,
          "data-direction": "auto",
        }),
      );
    }

    return true;
  });

  return DecorationSet.create(doc, decorations);
}

export const TextDirectionExtension = Extension.create<TextDirectionOptions>({
  name: "kaghazTextDirection",

  addOptions() {
    return {
      types: [
        "paragraph",
        "heading",
        "bulletList",
        "orderedList",
        "tableCell",
        "tableHeader",
      ],
      defaultFallback: "ltr",
    };
  },

  addGlobalAttributes() {
    return [
      {
        types: this.options.types,
        attributes: {
          dir: {
            default: "auto" as TextDirection,
            parseHTML: (element: HTMLElement): TextDirection => {
              const explicit =
                element.getAttribute("data-direction") ??
                element.getAttribute("dir");
              if (explicit === "rtl" || explicit === "ltr" || explicit === "auto") {
                return explicit;
              }
              return "auto";
            },
            renderHTML: (attributes: Record<string, unknown>) => {
              const dir = attributes.dir;
              if (dir === "rtl" || dir === "ltr") {
                return { dir };
              }
              return { dir: "auto", "data-direction": "auto" };
            },
          },
        },
      },
    ];
  },

  addCommands() {
    return {
      setTextDirection:
        (direction: TextDirection) =>
        ({ state, tr, dispatch }) => {
          const { from, to } = state.selection;
          const blockTargets = new Set(["paragraph", "heading", "bulletList", "orderedList"]);
          let updated = false;

          state.doc.nodesBetween(from, to, (node, pos) => {
            if (blockTargets.has(node.type.name)) {
              tr.setNodeMarkup(pos, undefined, {
                ...node.attrs,
                dir: direction,
              });
              updated = true;
            }
            return true;
          });

          if (!updated) {
            state.doc.nodesBetween(from, to, (node, pos) => {
              if (this.options.types.includes(node.type.name)) {
                tr.setNodeMarkup(pos, undefined, {
                  ...node.attrs,
                  dir: direction,
                });
                updated = true;
              }
              return true;
            });
          }

          if (updated && dispatch) {
            dispatch(tr);
          }
          return updated;
        },
    };
  },

  addKeyboardShortcuts() {
    return {
      "Mod-Shift-ArrowRight": () =>
        this.editor
          .chain()
          .focus()
          .setTextDirection("rtl")
          .setTextAlignment("start")
          .run(),
      "Mod-Shift-ArrowLeft": () =>
        this.editor
          .chain()
          .focus()
          .setTextDirection("ltr")
          .setTextAlignment("start")
          .run(),
    };
  },

  addProseMirrorPlugins() {
    const targetTypes = new Set(this.options.types);
    const getFallback = (): ResolvedDirection => this.options.defaultFallback;

    return [
      new Plugin({
        key: autoDirectionPluginKey,
        state: {
          init: (_config, state) =>
            buildAutoDirectionDecorations(state.doc, targetTypes, getFallback()),
          apply: (tr, oldSet, _oldState, newState) => {
            if (!tr.docChanged) {
              return oldSet;
            }
            return buildAutoDirectionDecorations(
              newState.doc,
              targetTypes,
              getFallback(),
            );
          },
        },
        props: {
          decorations(state) {
            return autoDirectionPluginKey.getState(state) as DecorationSet | undefined;
          },
        },
      }),
    ];
  },
});
