// @vitest-environment jsdom
import { Editor } from "@tiptap/core";
import { afterEach, describe, expect, it } from "vitest";
import { ZWNJ } from "../bidi/persianInput";
import { createKaghazExtensions } from "./index";

const activeEditors: Editor[] = [];

function createTestEditor(content?: string) {
  const editor = new Editor({
    extensions: createKaghazExtensions(),
    content: content ?? "<p></p>",
  });
  activeEditors.push(editor);
  return editor;
}

afterEach(() => {
  while (activeEditors.length > 0) {
    const editor = activeEditors.pop();
    editor?.destroy();
  }
});

describe("Kaghaz TipTap v3 extensions & BiDi engine", () => {
  it("initializes cleanly with all custom nodes and marks", () => {
    const editor = createTestEditor();
    expect(editor.schema.nodes.paragraph).toBeDefined();
    expect(editor.schema.nodes.heading).toBeDefined();
    expect(editor.schema.nodes.bulletList).toBeDefined();
    expect(editor.schema.nodes.orderedList).toBeDefined();
    expect(editor.schema.nodes.listItem).toBeDefined();
    expect(editor.schema.nodes.table).toBeDefined();
    expect(editor.schema.nodes.tab).toBeDefined();
    expect(editor.schema.nodes.sectionBreak).toBeDefined();
    expect(editor.schema.marks.textStyle).toBeDefined();
    expect(editor.schema.marks.underline).toBeDefined();
    expect(editor.schema.marks.scriptPosition).toBeDefined();
    expect(editor.schema.marks.link).toBeDefined();
  });

  it("auto-resolves DOM dir='rtl' for Persian while keeping attrs.dir='auto'", () => {
    const editor = createTestEditor();
    editor.commands.insertContent("سلام دنیا با Kaghaz");

    const json = editor.getJSON();
    const firstParagraph = json.content?.[0];
    expect(firstParagraph?.attrs?.dir).toBe("auto");

    const pElement = editor.view.dom.querySelector("p");
    expect(pElement?.getAttribute("dir")).toBe("rtl");
    expect(pElement?.getAttribute("data-direction")).toBe("auto");
  });

  it("auto-resolves DOM dir='ltr' for English while keeping attrs.dir='auto'", () => {
    const editor = createTestEditor();
    editor.commands.insertContent("Hello Kaghaz World");

    const json = editor.getJSON();
    const firstParagraph = json.content?.[0];
    expect(firstParagraph?.attrs?.dir).toBe("auto");

    const pElement = editor.view.dom.querySelector("p");
    expect(pElement?.getAttribute("dir")).toBe("ltr");
  });

  it("inserts U+200C (ZWNJ) via insertZwnj and Shift+Space inside undo history", () => {
    const editor = createTestEditor();
    editor.commands.insertContent("می");
    editor.commands.insertZwnj();
    editor.commands.insertContent("روم");

    expect(editor.getText()).toBe(`می${ZWNJ}روم`);

    // Shift+Space keydown handler
    const shiftSpace = new KeyboardEvent("keydown", {
      key: " ",
      code: "Space",
      shiftKey: true,
      bubbles: true,
      cancelable: true,
    });
    editor.view.someProp("handleKeyDown", (fn) => fn(editor.view, shiftSpace));
    expect(editor.getText()).toBe(`می${ZWNJ}روم${ZWNJ}`);

    editor.commands.undo();
    expect(editor.getText()).toBe(`می${ZWNJ}روم`);
  });

  it("switches explicit direction and start alignment via setTextDirection & shortcuts", () => {
    const editor = createTestEditor();
    editor.commands.insertContent("متن تست");
    editor.commands.setTextAlignment("center");
    editor.commands.setTextDirection("rtl");

    const firstParagraph = editor.getJSON().content?.[0];
    expect(firstParagraph?.attrs?.dir).toBe("rtl");

    const pElement = editor.view.dom.querySelector("p");
    expect(pElement?.getAttribute("dir")).toBe("rtl");
  });

  it("supports Persian ordered lists, typography marks, tabs, and RTL tables", () => {
    const editor = createTestEditor();
    editor
      .chain()
      .focus()
      .insertContent("فهرست آزمایشی")
      .setOrderedListFormat("persian")
      .run();

    const olElement = editor.view.dom.querySelector("ol");
    expect(olElement?.getAttribute("data-number-format")).toBe("persian");

    editor.commands.setContent("<p>Test</p>");
    editor.commands.selectAll();
    editor
      .chain()
      .setFontPair("Inter", "Vazirmatn")
      .setFontSizePt(14.5)
      .setTextColor("#1E293B")
      .setTextBackgroundColor("#FEF08A")
      .setInlineDirection("ltr")
      .setUnderlineStyle("double")
      .toggleSuperscript()
      .run();

    const pJson = editor.getJSON().content?.[0];
    const marks = pJson?.content?.[0]?.marks ?? [];
    const textStyle = marks.find((m) => m.type === "textStyle");
    expect(textStyle?.attrs).toMatchObject({
      fontFamily: "Inter",
      csFontFamily: "Vazirmatn",
      fontSizePt: 14.5,
      color: "#1E293B",
      backgroundColor: "#FEF08A",
      direction: "ltr",
    });

    const underline = marks.find((m) => m.type === "underline");
    expect(underline?.attrs?.underlineStyle).toBe("double");

    const script = marks.find((m) => m.type === "scriptPosition");
    expect(script?.attrs?.script).toBe("superscript");

    editor.commands.insertTab();
    expect(editor.getJSON().content?.[0]?.content?.some((n) => n.type === "tab")).toBe(
      true,
    );

    editor.commands.insertTable({ rows: 2, cols: 2, withHeaderRow: true });
    editor.commands.setTableBidiVisual(true);
    const tableNode = editor.getJSON().content?.find((n) => n.type === "table");
    expect(tableNode?.attrs?.bidiVisual).toBe(true);
    expect(editor.view.dom.querySelector("table")?.getAttribute("dir")).toBe("rtl");
  });
});
