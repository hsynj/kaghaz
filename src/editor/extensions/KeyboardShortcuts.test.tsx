// @vitest-environment jsdom
import { cleanup, render, waitFor } from "@testing-library/react";
import { Editor } from "@tiptap/core";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import * as tauriClient from "../../services/tauriClient";
import {
  createDefaultDocument,
  useDocumentStore,
} from "../../store/documentStore";
import { ZWNJ } from "../bidi/persianInput";
import { createKaghazExtensions } from "./index";

vi.mock("../../services/tauriClient", () => ({
  newDocument: vi.fn(),
  openDocx: vi.fn(),
  saveDocx: vi.fn(),
  takePendingOpenPath: vi.fn().mockResolvedValue(null),
  pickSavePdfPath: vi.fn(),
  exportPdf: vi.fn(),
  listRecoverySnapshots: vi.fn().mockResolvedValue([]),
  saveRecoverySnapshot: vi.fn().mockResolvedValue(undefined),
  deleteRecoverySnapshot: vi.fn().mockResolvedValue(undefined),
  loadRecoverySnapshot: vi.fn(),
  subscribeWindowCloseRequested: vi.fn().mockResolvedValue(() => {}),
  destroyCurrentWindow: vi.fn().mockResolvedValue(undefined),
  subscribeLoadProgress: vi.fn().mockResolvedValue(() => {}),
  normalizeAppError: vi.fn((err: unknown) => ({
    code: "INTERNAL",
    message: err instanceof Error ? err.message : String(err),
  })),
}));

beforeAll(() => {
  const emptyRectList = () =>
    ({
      length: 0,
      item: () => null,
      [Symbol.iterator]: function* () {},
    }) as unknown as DOMRectList;

  const zeroRect = () =>
    ({
      x: 0,
      y: 0,
      top: 0,
      left: 0,
      bottom: 0,
      right: 0,
      width: 0,
      height: 0,
      toJSON: () => ({}),
    }) as DOMRect;

  if (typeof Text !== "undefined") {
    if (!("getClientRects" in Text.prototype)) {
      Object.defineProperty(Text.prototype, "getClientRects", {
        value: emptyRectList,
        configurable: true,
      });
    }
    if (!("getBoundingClientRect" in Text.prototype)) {
      Object.defineProperty(Text.prototype, "getBoundingClientRect", {
        value: zeroRect,
        configurable: true,
      });
    }
  }
  if (typeof Range !== "undefined") {
    if (!Range.prototype.getClientRects) {
      Range.prototype.getClientRects = emptyRectList;
    }
    if (!Range.prototype.getBoundingClientRect) {
      Range.prototype.getBoundingClientRect = zeroRect;
    }
  }
});

const activeEditors: Editor[] = [];

function createTestEditor(content = "<p>Hello سلام</p>") {
  const editor = new Editor({
    extensions: createKaghazExtensions(),
    content,
  });
  activeEditors.push(editor);
  return editor;
}

function dispatchEditorKey(
  editor: Editor,
  init: KeyboardEventInit,
): KeyboardEvent {
  const event = new KeyboardEvent("keydown", {
    bubbles: true,
    cancelable: true,
    ...init,
  });
  editor.view.someProp("handleKeyDown", (fn) => fn(editor.view, event));
  return event;
}

afterEach(() => {
  cleanup();
  while (activeEditors.length > 0) {
    activeEditors.pop()?.destroy();
  }
  vi.clearAllMocks();
});

describe("KaghazKeyboardShortcuts (editor formatting & BiDi, layout-independent)", () => {
  it.each([
    {
      layout: "English",
      keys: {
        bold: "b",
        italic: "i",
        underline: "u",
        strike: "X",
        undo: "z",
        redoY: "y",
        redoShiftZ: "Z",
      },
    },
    {
      layout: "Persian",
      keys: {
        bold: "ذ",
        italic: "ه",
        underline: "ع",
        strike: "ط",
        undo: "ظ",
        redoY: "غ",
        redoShiftZ: "ظ",
      },
    },
  ])(
    "toggles Bold, Italic, Underline, Strikethrough, Undo, and Redo on $layout layout",
    ({ keys }) => {
      const editor = createTestEditor("<p>Sample text</p>");
      editor.commands.selectAll();

      // Bold (Ctrl+B)
      const boldEvent = dispatchEditorKey(editor, {
        key: keys.bold,
        code: "KeyB",
        ctrlKey: true,
      });
      expect(boldEvent.defaultPrevented).toBe(true);
      expect(editor.isActive("bold")).toBe(true);

      // Italic (Ctrl+I)
      const italicEvent = dispatchEditorKey(editor, {
        key: keys.italic,
        code: "KeyI",
        ctrlKey: true,
      });
      expect(italicEvent.defaultPrevented).toBe(true);
      expect(editor.isActive("italic")).toBe(true);

      // Underline (Ctrl+U)
      const underlineEvent = dispatchEditorKey(editor, {
        key: keys.underline,
        code: "KeyU",
        ctrlKey: true,
      });
      expect(underlineEvent.defaultPrevented).toBe(true);
      expect(editor.isActive("underline")).toBe(true);

      // Strikethrough (Ctrl+Shift+X)
      const strikeEvent = dispatchEditorKey(editor, {
        key: keys.strike,
        code: "KeyX",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(strikeEvent.defaultPrevented).toBe(true);
      expect(editor.isActive("strike")).toBe(true);

      // Undo (Ctrl+Z) undoes strike
      const undoEvent = dispatchEditorKey(editor, {
        key: keys.undo,
        code: "KeyZ",
        ctrlKey: true,
      });
      expect(undoEvent.defaultPrevented).toBe(true);
      expect(editor.isActive("strike")).toBe(false);

      // Redo via Ctrl+Y
      const redoYEvent = dispatchEditorKey(editor, {
        key: keys.redoY,
        code: "KeyY",
        ctrlKey: true,
      });
      expect(redoYEvent.defaultPrevented).toBe(true);
      expect(editor.isActive("strike")).toBe(true);

      // Undo then Redo via Ctrl+Shift+Z
      dispatchEditorKey(editor, {
        key: keys.undo,
        code: "KeyZ",
        ctrlKey: true,
      });
      expect(editor.isActive("strike")).toBe(false);

      const redoShiftZEvent = dispatchEditorKey(editor, {
        key: keys.redoShiftZ,
        code: "KeyZ",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(redoShiftZEvent.defaultPrevented).toBe(true);
      expect(editor.isActive("strike")).toBe(true);
    },
  );

  it.each([
    {
      layout: "English",
      digits: { d0: "0", d1: "1", d2: "2", d3: "3", d7: "&", d8: "*" },
      align: { left: "L", center: "E", right: "R", justify: "J" },
    },
    {
      layout: "Persian",
      digits: { d0: "۰", d1: "۱", d2: "۲", d3: "۳", d7: "۷", d8: "۸" },
      align: { left: "م", center: "ث", right: "ق", justify: "ت" },
    },
  ])(
    "applies Headings, Normal Paragraph, Alignment, Lists, BiDi, and ZWNJ on $layout layout",
    ({ digits, align }) => {
      const editor = createTestEditor("<p>متن آزمایشی</p>");
      editor.commands.focus("end");

      // Headings 1-3 & Normal Paragraph (Ctrl+Alt+1..3, Ctrl+Alt+0)
      dispatchEditorKey(editor, {
        key: digits.d1,
        code: "Digit1",
        ctrlKey: true,
        altKey: true,
      });
      expect(editor.isActive("heading", { level: 1 })).toBe(true);

      dispatchEditorKey(editor, {
        key: digits.d2,
        code: "Digit2",
        ctrlKey: true,
        altKey: true,
      });
      expect(editor.isActive("heading", { level: 2 })).toBe(true);

      dispatchEditorKey(editor, {
        key: digits.d3,
        code: "Digit3",
        ctrlKey: true,
        altKey: true,
      });
      expect(editor.isActive("heading", { level: 3 })).toBe(true);

      dispatchEditorKey(editor, {
        key: digits.d0,
        code: "Digit0",
        ctrlKey: true,
        altKey: true,
      });
      expect(editor.isActive("paragraph")).toBe(true);
      expect(editor.isActive("heading")).toBe(false);

      // Text alignment (Ctrl+Shift+L / E / R / J)
      dispatchEditorKey(editor, {
        key: align.left,
        code: "KeyL",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(editor.getAttributes("paragraph").alignment).toBe("left");

      dispatchEditorKey(editor, {
        key: align.center,
        code: "KeyE",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(editor.getAttributes("paragraph").alignment).toBe("center");

      dispatchEditorKey(editor, {
        key: align.right,
        code: "KeyR",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(editor.getAttributes("paragraph").alignment).toBe("right");

      dispatchEditorKey(editor, {
        key: align.justify,
        code: "KeyJ",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(editor.getAttributes("paragraph").alignment).toBe("justify");

      // BiDi direction (Ctrl+Shift+ArrowRight / ArrowLeft)
      dispatchEditorKey(editor, {
        key: "ArrowRight",
        code: "ArrowRight",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(editor.getAttributes("paragraph").dir).toBe("rtl");
      expect(editor.getAttributes("paragraph").alignment).toBe("start");

      dispatchEditorKey(editor, {
        key: "ArrowLeft",
        code: "ArrowLeft",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(editor.getAttributes("paragraph").dir).toBe("ltr");
      expect(editor.getAttributes("paragraph").alignment).toBe("start");

      // Ordered & Bullet Lists (Ctrl+Shift+7 / 8)
      dispatchEditorKey(editor, {
        key: digits.d7,
        code: "Digit7",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(editor.isActive("orderedList")).toBe(true);

      dispatchEditorKey(editor, {
        key: digits.d8,
        code: "Digit8",
        ctrlKey: true,
        shiftKey: true,
      });
      expect(editor.isActive("bulletList")).toBe(true);

      // Shift+Space still inserts ZWNJ cleanly
      const zwnjEvent = dispatchEditorKey(editor, {
        key: " ",
        code: "Space",
        shiftKey: true,
      });
      expect(zwnjEvent.defaultPrevented).toBe(true);
      expect(editor.getText()).toContain(`متن آزمایشی${ZWNJ}`);
    },
  );
});

describe("Global App Hotkeys (capture phase, English & Persian layouts)", () => {
  beforeEach(() => {
    useDocumentStore.setState({
      document: createDefaultDocument(),
      currentPath: "/tmp/existing.docx",
      fileName: "existing.docx",
      isDirty: false,
      zoomPercent: 100,
      activeRibbonTab: "home",
      activeDirection: "auto",
    });

    vi.mocked(tauriClient.newDocument).mockResolvedValue({
      filePath: null,
      fileName: "Untitled.docx",
      document: createDefaultDocument(),
    });
    vi.mocked(tauriClient.openDocx).mockResolvedValue(null);
    vi.mocked(tauriClient.saveDocx).mockResolvedValue({
      saved: true,
      filePath: "/tmp/existing.docx",
      fileName: "existing.docx",
    });
    vi.mocked(tauriClient.pickSavePdfPath).mockResolvedValue("/tmp/existing.pdf");
    vi.mocked(tauriClient.exportPdf).mockResolvedValue("/tmp/existing.pdf");
  });

  it.each([
    {
      layout: "English",
      keys: { n: "n", o: "o", s: "s", shiftS: "S", p: "p", eq: "=", minus: "-", zero: "0" },
    },
    {
      layout: "Persian",
      keys: { n: "د", o: "خ", s: "س", shiftS: "س", p: "ح", eq: "=", minus: "-", zero: "۰" },
    },
  ])(
    "handles New, Open, Save, Save As, Export PDF, and Zoom hotkeys on $layout layout",
    async ({ keys }) => {
      const printSpy = vi.spyOn(window, "print").mockImplementation(() => {});

      const { container, getByText, getByTitle } = render(<App />);
      await waitFor(() => {
        expect(container.querySelector(".ProseMirror")).not.toBeNull();
      });

      const waitUntilIdle = async () => {
        await waitFor(() => {
          expect(
            getByTitle("New Document (Ctrl+N)").hasAttribute("disabled"),
          ).toBe(false);
        });
      };

      const proseMirror = container.querySelector(".ProseMirror") as HTMLElement;

      // Ctrl+S (Save) dispatched from inside ProseMirror is still caught in capture phase
      const saveEvent = new KeyboardEvent("keydown", {
        key: keys.s,
        code: "KeyS",
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      });
      proseMirror.dispatchEvent(saveEvent);
      expect(saveEvent.defaultPrevented).toBe(true);
      await waitFor(() => {
        expect(tauriClient.saveDocx).toHaveBeenCalledTimes(1);
      });
      expect(vi.mocked(tauriClient.saveDocx).mock.calls[0]?.[0].filePath).toBe(
        "/tmp/existing.docx",
      );
      await waitUntilIdle();

      // Ctrl+Shift+S (Save As)
      const saveAsEvent = new KeyboardEvent("keydown", {
        key: keys.shiftS,
        code: "KeyS",
        ctrlKey: true,
        shiftKey: true,
        bubbles: true,
        cancelable: true,
      });
      proseMirror.dispatchEvent(saveAsEvent);
      expect(saveAsEvent.defaultPrevented).toBe(true);
      await waitFor(() => {
        expect(tauriClient.saveDocx).toHaveBeenCalledTimes(2);
      });
      expect(vi.mocked(tauriClient.saveDocx).mock.calls[1]?.[0].filePath).toBeNull();
      await waitUntilIdle();

      // Ctrl+N (New Document)
      const newEvent = new KeyboardEvent("keydown", {
        key: keys.n,
        code: "KeyN",
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      });
      window.dispatchEvent(newEvent);
      expect(newEvent.defaultPrevented).toBe(true);
      await waitFor(() => {
        expect(tauriClient.newDocument).toHaveBeenCalledWith("a4", "auto");
      });
      await waitUntilIdle();

      // Ctrl+O (Open .docx)
      const openEvent = new KeyboardEvent("keydown", {
        key: keys.o,
        code: "KeyO",
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      });
      window.dispatchEvent(openEvent);
      expect(openEvent.defaultPrevented).toBe(true);
      await waitFor(() => {
        expect(tauriClient.openDocx).toHaveBeenCalledTimes(1);
      });
      await waitUntilIdle();

      // Ctrl+P (Export PDF)
      const printEvent = new KeyboardEvent("keydown", {
        key: keys.p,
        code: "KeyP",
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      });
      window.dispatchEvent(printEvent);
      expect(printEvent.defaultPrevented).toBe(true);
      await waitFor(() => {
        expect(tauriClient.pickSavePdfPath).toHaveBeenCalledTimes(1);
        expect(tauriClient.exportPdf).toHaveBeenCalledTimes(1);
      });
      expect(printSpy).not.toHaveBeenCalled();
      await waitFor(() => {
        expect(getByText("PDF exported: existing.pdf")).toBeTruthy();
      });
      await waitUntilIdle();

      // Zoom In (Ctrl+Equal & Ctrl+NumpadAdd)
      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: keys.eq,
          code: "Equal",
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
      expect(useDocumentStore.getState().zoomPercent).toBe(110);

      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "+",
          code: "NumpadAdd",
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
      expect(useDocumentStore.getState().zoomPercent).toBe(120);

      // Ctrl+Alt+Digit0 must NOT reset zoom (reserved for Normal Paragraph)
      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: keys.zero,
          code: "Digit0",
          ctrlKey: true,
          altKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
      expect(useDocumentStore.getState().zoomPercent).toBe(120);

      // Zoom Out (Ctrl+Minus & Ctrl+NumpadSubtract)
      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: keys.minus,
          code: "Minus",
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
      expect(useDocumentStore.getState().zoomPercent).toBe(110);

      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "-",
          code: "NumpadSubtract",
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
      expect(useDocumentStore.getState().zoomPercent).toBe(100);

      // Zoom In once, then Reset Zoom (Ctrl+Digit0 & Ctrl+Numpad0)
      useDocumentStore.getState().setZoomPercent(140);
      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: keys.zero,
          code: "Digit0",
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
      expect(useDocumentStore.getState().zoomPercent).toBe(100);

      useDocumentStore.getState().setZoomPercent(80);
      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "0",
          code: "Numpad0",
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
      expect(useDocumentStore.getState().zoomPercent).toBe(100);

      printSpy.mockRestore();
    },
  );

  it("does not export or show a toast when the PDF save dialog is cancelled", async () => {
    vi.mocked(tauriClient.pickSavePdfPath).mockResolvedValueOnce(null);

    const { container, queryByTestId } = render(<App />);
    await waitFor(() => {
      expect(container.querySelector(".ProseMirror")).not.toBeNull();
    });

    window.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "p",
        code: "KeyP",
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      }),
    );

    await waitFor(() => {
      expect(tauriClient.pickSavePdfPath).toHaveBeenCalledTimes(1);
    });
    expect(tauriClient.exportPdf).not.toHaveBeenCalled();
    expect(queryByTestId("toast-container")).toBeNull();
  });

  it("renders an error toast when exportPdf rejects", async () => {
    vi.mocked(tauriClient.exportPdf).mockRejectedValueOnce(
      "Failed to write PDF: Permission denied",
    );

    const { container, getByTestId, getByText } = render(<App />);
    await waitFor(() => {
      expect(container.querySelector(".ProseMirror")).not.toBeNull();
    });

    window.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "p",
        code: "KeyP",
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      }),
    );

    await waitFor(() => {
      expect(getByTestId("toast-error")).toBeTruthy();
    });
    expect(getByText("PDF export failed")).toBeTruthy();
    expect(getByText("Failed to write PDF: Permission denied")).toBeTruthy();
  });
});
