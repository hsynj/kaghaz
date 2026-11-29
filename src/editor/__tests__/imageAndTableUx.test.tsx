// @vitest-environment jsdom
import { Editor, type JSONContent } from "@tiptap/core";
import { EditorContent, type NodeViewProps } from "@tiptap/react";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { astToTipTap } from "../../bridge/astToTipTap";
import { tipTapToAst } from "../../bridge/tipTapToAst";
import { TableToolbar } from "../../components/TableToolbar/TableToolbar";
import { createDefaultPageSetup } from "../../store/documentStore";
import { KAGHAZ_SCHEMA_VERSION, type KaghazDocument } from "../../types/ast";
import { createKaghazExtensions } from "../extensions";
import { ImageNodeView } from "../nodeviews/ImageNodeView";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function createBaseDocument(): KaghazDocument {
  return {
    schemaVersion: KAGHAZ_SCHEMA_VERSION,
    metadata: {
      title: "Test Document",
      createdAt: "2026-01-01T00:00:00Z",
      modifiedAt: "2026-01-01T00:00:00Z",
    },
    sections: [
      {
        id: "sec-1",
        pageSetup: createDefaultPageSetup(),
        blocks: [],
      },
    ],
  };
}

function createEditorWithContent(content: Record<string, unknown>): Editor {
  return new Editor({
    extensions: createKaghazExtensions({ defaultFallbackDirection: "ltr" }),
    content,
  });
}

function getTableDimensions(editor: Editor): { rows: number; cols: number } {
  const json: JSONContent = editor.getJSON();
  const table = json.content?.find((node) => node.type === "table");
  if (!table || !table.content) {
    return { rows: 0, cols: 0 };
  }
  const rows = table.content.filter((row) => row.type === "tableRow");
  const cols = rows[0]?.content?.length ?? 0;
  return { rows: rows.length, cols };
}

describe("Interactive Image Resizer & AST round-trip", () => {
  const roots: Array<{ root: Root; container: HTMLDivElement }> = [];
  const editors: Editor[] = [];

  afterEach(() => {
    for (const { root, container } of roots.splice(0)) {
      act(() => {
        root.unmount();
      });
      container.remove();
    }
    for (const editor of editors.splice(0)) {
      editor.destroy();
    }
  });

  it("writes exact widthTwips/heightTwips on resize and round-trips through tipTapToAst", () => {
    const editor = createEditorWithContent({
      type: "doc",
      content: [
        {
          type: "paragraph",
          content: [
            {
              type: "image",
              attrs: {
                src: "data:image/png;base64,iVBORw0KGgo=",
                mimeType: "image/png",
                widthTwips: 3000,
                heightTwips: 1500,
                alt: "Diagram",
              },
            },
          ],
        },
      ],
    });
    editors.push(editor);

    // Select the image node at pos 1 and update its dimensions (320px x 160px -> 4800 x 2400 twips)
    editor.commands.setNodeSelection(1);
    const nextWidthPx = 320;
    const nextHeightPx = 160;
    const updated = editor.commands.updateAttributes("image", {
      widthTwips: Math.round(nextWidthPx * 15),
      heightTwips: Math.round(nextHeightPx * 15),
    });
    expect(updated).toBe(true);

    const ast = tipTapToAst(editor.getJSON(), createBaseDocument());
    const firstBlock = ast.sections[0]?.blocks[0];
    expect(firstBlock?.type).toBe("paragraph");
    if (firstBlock?.type !== "paragraph") {
      throw new Error("Expected paragraph block");
    }

    const imageInline = firstBlock.inlines[0];
    expect(imageInline?.type).toBe("image");
    if (imageInline?.type !== "image") {
      throw new Error("Expected image inline");
    }

    expect(imageInline.widthTwips).toBe(4800);
    expect(imageInline.heightTwips).toBe(2400);
    expect(imageInline.mimeType).toBe("image/png");
    expect(imageInline.alt).toBe("Diagram");

    // Verify lossless round-trip back to TipTap JSON
    const roundTripped = astToTipTap(ast);
    const rtImage = roundTripped.content?.[0]?.content?.[0];
    expect(rtImage?.attrs?.widthTwips).toBe(4800);
    expect(rtImage?.attrs?.heightTwips).toBe(2400);
  });

  it("renders ImageNodeView with lazy/async attrs, corner handles, and updates twips on preset click", () => {
    const editor = createEditorWithContent({
      type: "doc",
      content: [
        {
          type: "paragraph",
          content: [
            {
              type: "image",
              attrs: {
                src: "data:image/png;base64,iVBORw0KGgo=",
                mimeType: "image/png",
                widthTwips: 3000,
                heightTwips: 1500,
                alt: "Sample",
              },
            },
          ],
        },
      ],
    });
    editors.push(editor);

    const imageNode = editor.state.doc.nodeAt(1);
    expect(imageNode).not.toBeNull();

    const updateAttributes = vi.fn();
    const deleteNode = vi.fn();

    const container = document.createElement("div");
    document.body.appendChild(container);
    const root = createRoot(container);
    roots.push({ root, container });

    const mockProps = {
      editor,
      node: imageNode!,
      decorations: [],
      innerDecorations: [],
      view: editor.view,
      selected: true,
      extension: editor.extensionManager.extensions.find((e) => e.name === "image")!,
      HTMLAttributes: {},
      getPos: () => 1,
      updateAttributes,
      deleteNode,
    } as unknown as NodeViewProps;

    act(() => {
      root.render(<ImageNodeView {...mockProps} />);
    });

    const img = container.querySelector("img");
    expect(img).not.toBeNull();
    expect(img?.getAttribute("loading")).toBe("lazy");
    expect(img?.getAttribute("decoding")).toBe("async");
    expect(img?.getAttribute("width")).toBe("200");
    expect(img?.getAttribute("height")).toBe("100");

    // 4 corner handles should be rendered when selected
    const handles = container.querySelectorAll(".kaghaz-image-handle");
    expect(handles.length).toBe(4);

    // Clicking 50% width preset (fallback printable width 602px -> 301px x 151px)
    const btn50 = Array.from(container.querySelectorAll("button")).find(
      (btn) => btn.textContent?.trim() === "50%",
    );
    expect(btn50).toBeDefined();

    act(() => {
      btn50?.click();
    });

    expect(updateAttributes).toHaveBeenCalledWith({
      widthTwips: Math.round(301 * 15),
      heightTwips: Math.round(151 * 15),
    });

    // Clicking Align Center updates the parent paragraph alignment
    const alignCenterBtn = container.querySelector(
      'button[aria-label="Align Center"]',
    ) as HTMLButtonElement | null;
    expect(alignCenterBtn).not.toBeNull();

    act(() => {
      alignCenterBtn?.click();
    });

    const paragraphAttrs = editor.getJSON().content?.[0]?.attrs;
    expect(paragraphAttrs?.alignment).toBe("center");

    // Clicking Behind Text wrap mode button updates wrapMode attribute
    const behindBtn = container.querySelector(
      'button[aria-label="Behind Text"]',
    ) as HTMLButtonElement | null;
    expect(behindBtn).not.toBeNull();
    act(() => {
      behindBtn?.click();
    });
    expect(updateAttributes).toHaveBeenCalledWith({ wrapMode: "behind" });

    // Clicking In Front of Text wrap mode button updates wrapMode attribute
    const inFrontBtn = container.querySelector(
      'button[aria-label="In Front of Text"]',
    ) as HTMLButtonElement | null;
    expect(inFrontBtn).not.toBeNull();
    act(() => {
      inFrontBtn?.click();
    });
    expect(updateAttributes).toHaveBeenCalledWith({ wrapMode: "inFront" });

    // Opacity slider exists with 10..100 bounds
    const opacitySlider = container.querySelector(
      'input[aria-label="Image opacity"]',
    ) as HTMLInputElement | null;
    expect(opacitySlider).not.toBeNull();
    expect(opacitySlider?.min).toBe("10");
    expect(opacitySlider?.max).toBe("100");
    expect(opacitySlider?.value).toBe("100");
  });

  it("persists image opacity and wrapMode attributes on KaghazImage", () => {
    const editor = createEditorWithContent({
      type: "doc",
      content: [
        {
          type: "paragraph",
          content: [
            {
              type: "image",
              attrs: {
                src: "data:image/png;base64,iVBORw0KGgo=",
                mimeType: "image/png",
                widthTwips: 3000,
                heightTwips: 1500,
                opacity: 0.45,
                wrapMode: "behind",
              },
            },
          ],
        },
      ],
    });
    editors.push(editor);

    const html = editor.getHTML();
    expect(html).toContain('data-opacity="0.45"');
    expect(html).toContain('data-wrap-mode="behind"');
    expect(html).toContain("opacity: 0.45");
  });

  it("mounts KaghazImage inside EditorContent with img in DOM", () => {
    const editor = createEditorWithContent({
      type: "doc",
      content: [
        {
          type: "paragraph",
          content: [
            {
              type: "image",
              attrs: {
                src: "data:image/png;base64,iVBORw0KGgo=",
                mimeType: "image/png",
                widthTwips: 3000,
                heightTwips: 1500,
              },
            },
          ],
        },
      ],
    });
    editors.push(editor);

    const container = document.createElement("div");
    document.body.appendChild(container);
    const root = createRoot(container);
    roots.push({ root, container });

    act(() => {
      root.render(<EditorContent editor={editor} />);
    });

    const imgs = container.querySelectorAll(".ProseMirror img:not(.ProseMirror-separator)");
    expect(imgs.length, container.innerHTML).toBe(1);
  });
});

describe("Contextual TableToolbar commands", () => {
  const roots: Array<{ root: Root; container: HTMLDivElement }> = [];
  const editors: Editor[] = [];

  afterEach(() => {
    for (const { root, container } of roots.splice(0)) {
      act(() => {
        root.unmount();
      });
      container.remove();
    }
    for (const editor of editors.splice(0)) {
      editor.destroy();
    }
  });

  it("shows only inside tables and mutates rows, columns, header, and table deletion", () => {
    const editor = createEditorWithContent({
      type: "doc",
      content: [
        { type: "paragraph", content: [{ type: "text", text: "Intro" }] },
        {
          type: "table",
          content: [
            {
              type: "tableRow",
              content: [
                {
                  type: "tableCell",
                  content: [{ type: "paragraph", content: [{ type: "text", text: "A1" }] }],
                },
                {
                  type: "tableCell",
                  content: [{ type: "paragraph", content: [{ type: "text", text: "B1" }] }],
                },
              ],
            },
            {
              type: "tableRow",
              content: [
                {
                  type: "tableCell",
                  content: [{ type: "paragraph", content: [{ type: "text", text: "A2" }] }],
                },
                {
                  type: "tableCell",
                  content: [{ type: "paragraph", content: [{ type: "text", text: "B2" }] }],
                },
              ],
            },
          ],
        },
      ],
    });
    editors.push(editor);

    const container = document.createElement("div");
    document.body.appendChild(container);
    const root = createRoot(container);
    roots.push({ root, container });

    // Cursor in paragraph outside table -> toolbar hidden
    editor.commands.setTextSelection(2);
    act(() => {
      root.render(<TableToolbar editor={editor} />);
    });
    expect(container.querySelector(".kaghaz-table-toolbar")).toBeNull();

    // Move cursor into first table cell ("A1")
    let firstCellTextPos = -1;
    editor.state.doc.descendants((node, pos) => {
      if (firstCellTextPos === -1 && node.isText && node.text === "A1") {
        firstCellTextPos = pos + 1;
        return false;
      }
      return true;
    });
    expect(firstCellTextPos).toBeGreaterThan(0);

    act(() => {
      editor.commands.setTextSelection(firstCellTextPos);
    });

    const toolbar = container.querySelector(".kaghaz-table-toolbar");
    expect(toolbar).not.toBeNull();

    // Single cell selected -> Merge Cells and Split Cell should be disabled
    const mergeBtn = container.querySelector(
      'button[aria-label="Merge Cells"]',
    ) as HTMLButtonElement | null;
    const splitBtn = container.querySelector(
      'button[aria-label="Split Cell"]',
    ) as HTMLButtonElement | null;
    expect(mergeBtn?.disabled).toBe(true);
    expect(splitBtn?.disabled).toBe(true);

    const clickAction = (label: string) => {
      const btn = container.querySelector(
        `button[aria-label="${label}"]`,
      ) as HTMLButtonElement | null;
      expect(btn).not.toBeNull();
      expect(btn?.disabled).toBe(false);
      act(() => {
        btn?.click();
      });
    };

    expect(getTableDimensions(editor)).toEqual({ rows: 2, cols: 2 });

    clickAction("Add Row Below");
    expect(getTableDimensions(editor)).toEqual({ rows: 3, cols: 2 });

    clickAction("Add Row Above");
    expect(getTableDimensions(editor)).toEqual({ rows: 4, cols: 2 });

    clickAction("Delete Row");
    expect(getTableDimensions(editor)).toEqual({ rows: 3, cols: 2 });

    clickAction("Add Column After");
    expect(getTableDimensions(editor)).toEqual({ rows: 3, cols: 3 });

    clickAction("Add Column Before");
    expect(getTableDimensions(editor)).toEqual({ rows: 3, cols: 4 });

    clickAction("Delete Column");
    expect(getTableDimensions(editor)).toEqual({ rows: 3, cols: 3 });

    clickAction("Toggle Header Row");
    const docJson: JSONContent = editor.getJSON();
    const tableJson = docJson.content?.find((n) => n.type === "table");
    expect(tableJson?.content?.[0]?.content?.[0]?.type).toBe("tableHeader");

    // Table Style selector switches data-table-style across presets
    const styleSelect = container.querySelector(
      'select[aria-label="Table Style"]',
    ) as HTMLSelectElement | null;
    expect(styleSelect).not.toBeNull();
    expect(styleSelect?.value).toBe("grid");

    act(() => {
      editor.chain().focus().setTableStyle("modern-blue").run();
    });
    expect(editor.getAttributes("table").tableStyle).toBe("modern-blue");
    expect(editor.getHTML()).toContain('data-table-style="modern-blue"');

    act(() => {
      editor.chain().focus().setTableStyle("minimal").run();
    });
    expect(editor.getAttributes("table").tableStyle).toBe("minimal");
    expect(editor.getHTML()).toContain('data-table-style="minimal"');

    clickAction("Delete Table");
    expect(getTableDimensions(editor)).toEqual({ rows: 0, cols: 0 });
    expect(container.querySelector(".kaghaz-table-toolbar")).toBeNull();
  });
});
