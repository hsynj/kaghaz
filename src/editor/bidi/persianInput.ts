import { Extension } from "@tiptap/core";
import { closeHistory } from "@tiptap/pm/history";
import { Plugin, PluginKey } from "@tiptap/pm/state";

export const ZWNJ = "\u200c";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    persianInput: {
      /** Inserts U+200C (Zero-Width Non-Joiner / نیم‌فاصله) at current selection. */
      insertZwnj: () => ReturnType;
    };
  }
}

const persianInputPluginKey = new PluginKey("kaghazPersianInput");

/**
 * TipTap extension mapping `Shift+Space` to U+200C (Zero-Width Non-Joiner)
 * cleanly inside ProseMirror's undo history.
 */
export const PersianInput = Extension.create({
  name: "persianInput",

  addCommands() {
    return {
      insertZwnj:
        () =>
        ({ tr, dispatch }) => {
          if (dispatch) {
            dispatch(closeHistory(tr.insertText(ZWNJ)));
          }
          return true;
        },
    };
  },

  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: persianInputPluginKey,
        props: {
          handleKeyDown(view, event) {
            if (
              event.shiftKey &&
              !event.ctrlKey &&
              !event.metaKey &&
              !event.altKey &&
              (event.code === "Space" || event.key === " ")
            ) {
              event.preventDefault();
              view.dispatch(closeHistory(view.state.tr.insertText(ZWNJ)));
              return true;
            }
            return false;
          },
        },
      }),
    ];
  },
});
