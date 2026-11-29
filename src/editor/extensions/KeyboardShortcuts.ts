import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";

export const keyboardShortcutsPluginKey = new PluginKey(
  "kaghazKeyboardShortcuts",
);

export interface KaghazKeyboardShortcutsOptions {
  onOpenFind?: () => void;
  onOpenReplace?: () => void;
}

/**
 * Unified, keyboard-layout-independent (`event.code`-based) formatting and
 * BiDi shortcut extension for Kaghaz.
 *
 * Uses physical key codes (`KeyB`, `KeyI`, `Digit1`, etc.) inside a high-priority
 * ProseMirror `handleKeyDown` plugin so shortcuts work identically on English,
 * Persian (where `event.key` emits 'ذ', 'ه', 'ع', ...), and other OS layouts.
 */
export const KaghazKeyboardShortcuts =
  Extension.create<KaghazKeyboardShortcutsOptions>({
    name: "kaghazKeyboardShortcuts",
    priority: 1000,

    addOptions() {
      return {
        onOpenFind: undefined,
        onOpenReplace: undefined,
      };
    },

    addProseMirrorPlugins() {
      const editor = this.editor;
      const options = this.options;

      return [
        new Plugin({
          key: keyboardShortcutsPluginKey,
          props: {
            handleKeyDown(_view, event) {
              if (event.isComposing) {
                return false;
              }

              const mod = event.ctrlKey || event.metaKey;
              if (!mod) {
                return false;
              }

              const { code, shiftKey, altKey } = event;

              // Find & Replace shortcuts work regardless of keyboard layout
              if (!altKey && !shiftKey && code === "KeyF") {
                event.preventDefault();
                options.onOpenFind?.();
                return true;
              }

              if (!altKey && !shiftKey && code === "KeyH") {
                event.preventDefault();
                options.onOpenReplace?.();
                return true;
              }

              if (!editor.isEditable) {
                return false;
              }

            const runAndConsume = (fn: () => boolean): boolean => {
              event.preventDefault();
              fn();
              return true;
            };

            // Ctrl/Cmd + Alt + 0..3 -> Normal Paragraph / Heading 1-3
            if (altKey && !shiftKey) {
              if (code === "Digit0" || code === "Numpad0") {
                return runAndConsume(() =>
                  editor.chain().focus().setParagraph().run(),
                );
              }
              if (code === "Digit1" || code === "Numpad1") {
                return runAndConsume(() =>
                  editor.chain().focus().toggleHeading({ level: 1 }).run(),
                );
              }
              if (code === "Digit2" || code === "Numpad2") {
                return runAndConsume(() =>
                  editor.chain().focus().toggleHeading({ level: 2 }).run(),
                );
              }
              if (code === "Digit3" || code === "Numpad3") {
                return runAndConsume(() =>
                  editor.chain().focus().toggleHeading({ level: 3 }).run(),
                );
              }
              return false;
            }

            if (altKey) {
              return false;
            }

            // Ctrl/Cmd + Shift + ...
            if (shiftKey) {
              switch (code) {
                case "KeyX":
                  return runAndConsume(() =>
                    editor.chain().focus().toggleStrike().run(),
                  );
                case "KeyZ":
                  return runAndConsume(() =>
                    editor.chain().focus().redo().run(),
                  );
                case "KeyL":
                  return runAndConsume(() =>
                    editor.chain().focus().setTextAlignment("left").run(),
                  );
                case "KeyE":
                  return runAndConsume(() =>
                    editor.chain().focus().setTextAlignment("center").run(),
                  );
                case "KeyR":
                  return runAndConsume(() =>
                    editor.chain().focus().setTextAlignment("right").run(),
                  );
                case "KeyJ":
                  return runAndConsume(() =>
                    editor.chain().focus().setTextAlignment("justify").run(),
                  );
                case "Digit7":
                  return runAndConsume(() =>
                    editor.chain().focus().toggleOrderedList().run(),
                  );
                case "Digit8":
                  return runAndConsume(() =>
                    editor.chain().focus().toggleBulletList().run(),
                  );
                case "ArrowRight":
                  return runAndConsume(() =>
                    editor
                      .chain()
                      .focus()
                      .setTextDirection("rtl")
                      .setTextAlignment("start")
                      .run(),
                  );
                case "ArrowLeft":
                  return runAndConsume(() =>
                    editor
                      .chain()
                      .focus()
                      .setTextDirection("ltr")
                      .setTextAlignment("start")
                      .run(),
                  );
                default:
                  return false;
              }
            }

            // Ctrl/Cmd + (no Shift, no Alt)
            switch (code) {
              case "KeyB":
                return runAndConsume(() =>
                  editor.chain().focus().toggleBold().run(),
                );
              case "KeyI":
                return runAndConsume(() =>
                  editor.chain().focus().toggleItalic().run(),
                );
              case "KeyU":
                return runAndConsume(() =>
                  editor.chain().focus().toggleUnderline().run(),
                );
              case "KeyZ":
                return runAndConsume(() =>
                  editor.chain().focus().undo().run(),
                );
              case "KeyY":
                return runAndConsume(() =>
                  editor.chain().focus().redo().run(),
                );
              default:
                return false;
            }
          },
        },
      }),
    ];
  },
});
