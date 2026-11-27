// @vitest-environment jsdom
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import type { Editor } from "@tiptap/react";
import { StrictMode, useState } from "react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { RibbonToolbar } from "../components/Ribbon/RibbonToolbar";
import { createDefaultPageSetup, useDocumentStore } from "../store/documentStore";
import type { PaginationProgressPayload, PaginationStorage } from "./extensions";
import { KaghazEditor } from "./KaghazEditor";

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

function EditorWithRibbonHarness() {
  const [editor, setEditor] = useState<Editor | null>(null);
  return (
    <div>
      <RibbonToolbar editor={editor} />
      <KaghazEditor onEditorReady={setEditor} />
    </div>
  );
}

describe("KaghazEditor interactivity, formatting, and table insertion", () => {
  afterEach(() => {
    cleanup();
    useDocumentStore.getState().setActiveRibbonTab("home");
    useDocumentStore.getState().setActiveDirection("auto");
    useDocumentStore.getState().updatePageSetup(() => createDefaultPageSetup());
  });

  it("mounts editable ProseMirror under React StrictMode and focuses on sheet click", async () => {
    let editorInstance: Editor | null = null;

    const { getByTestId, container } = render(
      <StrictMode>
        <KaghazEditor
          onEditorReady={(ed) => {
            editorInstance = ed;
          }}
        />
      </StrictMode>,
    );

    await waitFor(() => {
      expect(editorInstance).not.toBeNull();
    });

    const proseMirror = container.querySelector(".ProseMirror");
    expect(proseMirror).not.toBeNull();
    expect(proseMirror?.getAttribute("contenteditable")).toBe("true");
    expect(editorInstance!.isEditable).toBe(true);

    const sheet = getByTestId("kaghaz-page-sheet");
    fireEvent.click(sheet);

    editorInstance!.commands.insertContent("سلام Kaghaz");
    expect(editorInstance!.getText()).toContain("سلام Kaghaz");
  });

  it("toggles Bold and Italic via Ribbon buttons without losing selection and renders strong/em", async () => {
    let editorInstance: Editor | null = null;

    function TestHarness() {
      const [editor, setEditor] = useState<Editor | null>(null);
      return (
        <div>
          <RibbonToolbar editor={editor} />
          <KaghazEditor
            onEditorReady={(ed) => {
              editorInstance = ed;
              setEditor(ed);
            }}
          />
        </div>
      );
    }

    const { getByLabelText, container } = render(
      <StrictMode>
        <TestHarness />
      </StrictMode>,
    );

    await waitFor(() => {
      expect(editorInstance).not.toBeNull();
    });

    editorInstance!.commands.setContent("<p>Hello Kaghaz</p>");
    editorInstance!.commands.selectAll();

    const boldButton = getByLabelText("Bold");
    const italicButton = getByLabelText("Italic");

    fireEvent.mouseDown(boldButton);
    fireEvent.click(boldButton);

    await waitFor(() => {
      expect(editorInstance!.isActive("bold")).toBe(true);
      expect(container.querySelector(".ProseMirror strong")).not.toBeNull();
    });

    fireEvent.mouseDown(italicButton);
    fireEvent.click(italicButton);

    await waitFor(() => {
      expect(editorInstance!.isActive("italic")).toBe(true);
      expect(container.querySelector(".ProseMirror em")).not.toBeNull();
    });
  });

  it("inserts a 3x3 table from the Insert tab table grid picker", async () => {
    const { getByRole, getByTitle, getByLabelText, getByTestId, container } =
      render(
        <StrictMode>
          <EditorWithRibbonHarness />
        </StrictMode>,
      );

    await waitFor(() => {
      expect(container.querySelector(".ProseMirror")).not.toBeNull();
    });

    const insertTab = getByRole("tab", { name: "Insert" });
    fireEvent.mouseDown(insertTab);
    fireEvent.click(insertTab);

    const tableButton = getByTitle("Insert Table");
    fireEvent.mouseDown(tableButton);
    fireEvent.click(tableButton);

    expect(getByTestId("table-picker-popover")).not.toBeNull();

    const cell3x3 = getByLabelText("Insert 3 by 3 table");
    fireEvent.mouseDown(cell3x3);
    fireEvent.click(cell3x3);

    await waitFor(() => {
      const table = container.querySelector(".ProseMirror table");
      expect(table).not.toBeNull();
      expect(table?.querySelectorAll("tr").length).toBe(3);
      expect(table?.querySelectorAll("th").length).toBe(3);
      expect(table?.querySelectorAll("td").length).toBe(6);
    });
  });

  it("inserts a 5x4 table with 4 distinct colSpan=1 header cells in row 0", async () => {
    const { getByRole, getByTitle, getByLabelText, container } = render(
      <StrictMode>
        <EditorWithRibbonHarness />
      </StrictMode>,
    );

    await waitFor(() => {
      expect(container.querySelector(".ProseMirror")).not.toBeNull();
    });

    const insertTab = getByRole("tab", { name: "Insert" });
    fireEvent.mouseDown(insertTab);
    fireEvent.click(insertTab);

    const tableButton = getByTitle("Insert Table");
    fireEvent.mouseDown(tableButton);
    fireEvent.click(tableButton);

    const cell5x4 = getByLabelText("Insert 5 by 4 table");
    fireEvent.mouseDown(cell5x4);
    fireEvent.click(cell5x4);

    await waitFor(() => {
      const table = container.querySelector(".ProseMirror table");
      expect(table).not.toBeNull();
      const rows = table?.querySelectorAll("tr") ?? [];
      expect(rows.length).toBe(5);
      const headerCells = rows[0]?.querySelectorAll("th") ?? [];
      expect(headerCells.length).toBe(4);
      headerCells.forEach((cell) => {
        expect(cell.colSpan).toBe(1);
      });
      expect(table?.querySelectorAll("td").length).toBe(16);
    });
  });

  it("inserts a block-aware page-break spacer before an overflowing image without splitting it", async () => {
    let editorInstance: Editor | null = null;

    const { container, getByTestId } = render(
      <StrictMode>
        <KaghazEditor
          onEditorReady={(ed) => {
            editorInstance = ed;
          }}
        />
      </StrictMode>,
    );

    await waitFor(() => {
      expect(editorInstance).not.toBeNull();
    });

    const pngUri =
      "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

    // 10 paragraphs (~240px) + image block with heightTwips=11250 (750px) -> 990px > 930.5px A4 printable height
    editorInstance!.commands.setContent({
      type: "doc",
      content: [
        ...Array.from({ length: 10 }, (_, idx) => ({
          type: "paragraph",
          content: [{ type: "text", text: `Line ${idx + 1}` }],
        })),
        {
          type: "paragraph",
          content: [
            {
              type: "image",
              attrs: {
                src: pngUri,
                mimeType: "image/png",
                widthTwips: 6000,
                heightTwips: 11250,
                alt: "Tall Diagram",
              },
            },
          ],
        },
      ],
    });

    await waitFor(() => {
      const sheet = getByTestId("kaghaz-page-sheet");
      expect(sheet.getAttribute("data-total-pages")).toBe("2");
      const spacer = container.querySelector(".kaghaz-page-break-spacer");
      expect(spacer).not.toBeNull();
      expect(getByTestId("page-footer-1")).not.toBeNull();
      expect(getByTestId("page-header-2")).not.toBeNull();

      // Verify the spacer widget precedes the paragraph holding the overflowing image
      const nextSibling = spacer?.nextElementSibling;
      expect(nextSibling?.querySelector("img")).not.toBeNull();
    });
  });

  it("renders header, footer, and Persian page numbers via Layout Ribbon controls", async () => {
    let editorInstance: Editor | null = null;

    function TestHarness() {
      const [editor, setEditor] = useState<Editor | null>(null);
      return (
        <div>
          <RibbonToolbar editor={editor} />
          <KaghazEditor
            onEditorReady={(ed) => {
              editorInstance = ed;
              setEditor(ed);
            }}
          />
        </div>
      );
    }

    const { getByRole, getByLabelText, getByTestId, container } = render(
      <StrictMode>
        <TestHarness />
      </StrictMode>,
    );

    await waitFor(() => {
      expect(editorInstance).not.toBeNull();
    });

    const layoutTab = getByRole("tab", { name: "Layout" });
    fireEvent.mouseDown(layoutTab);
    fireEvent.click(layoutTab);

    const headerInput = getByLabelText("Header Text") as HTMLInputElement;
    const footerInput = getByLabelText("Footer Text") as HTMLInputElement;
    const pageNumToggle = getByLabelText("Toggle Page Numbers");

    fireEvent.change(headerInput, { target: { value: "سند رسمی کاغذ" } });
    fireEvent.change(footerInput, { target: { value: "پاورقی آزمایشی" } });
    fireEvent.click(pageNumToggle);

    const formatSelect = getByLabelText("Page Number Format") as HTMLSelectElement;
    fireEvent.change(formatSelect, { target: { value: "persian" } });

    await waitFor(() => {
      expect(getByTestId("page-header-1").textContent).toContain("سند رسمی کاغذ");
      expect(getByTestId("page-footer-1").textContent).toContain("پاورقی آزمایشی");
      expect(getByTestId("page-number-1").textContent).toBe("۱");
      expect(container.querySelector(".ProseMirror")).not.toBeNull();
    });
  });

  it("paginates a heavy 120-block document with 20 embedded images in at most 2 dispatches (zero infinite loop)", async () => {
    let editorInstance: Editor | null = null;

    const { container, getByTestId } = render(
      <StrictMode>
        <KaghazEditor
          onEditorReady={(ed) => {
            editorInstance = ed;
          }}
        />
      </StrictMode>,
    );

    await waitFor(() => {
      expect(editorInstance).not.toBeNull();
    });

    const pngUri =
      "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

    const blocks = Array.from({ length: 120 }, (_, idx) => {
      if (idx % 6 === 5) {
        return {
          type: "paragraph",
          content: [
            {
              type: "image",
              attrs: {
                src: pngUri,
                mimeType: "image/png",
                widthTwips: 6000,
                heightTwips: 7500, // 500px tall
                alt: `Figure ${idx + 1}`,
              },
            },
          ],
        };
      }
      return {
        type: "paragraph",
        content: [{ type: "text", text: `Heavy document paragraph #${idx + 1}` }],
      };
    });

    const storageMap = editorInstance!.storage as unknown as {
      kaghazPagination?: PaginationStorage;
    };
    const dispatchesBeforeLoad = storageMap.kaghazPagination?.dispatchCount ?? 0;

    editorInstance!.commands.setContent({
      type: "doc",
      content: blocks,
    });

    // Simulate all 20 real content images firing staggered `load` events back-to-back
    const imgs = container.querySelectorAll(
      ".ProseMirror img:not(.ProseMirror-separator)",
    );
    expect(imgs.length).toBe(20);
    imgs.forEach((img) => {
      img.dispatchEvent(new Event("load", { bubbles: false }));
    });

    await waitFor(
      () => {
        const sheet = getByTestId("kaghaz-page-sheet");
        const totalPages = Number(sheet.getAttribute("data-total-pages") ?? "1");
        expect(totalPages).toBeGreaterThanOrEqual(10);
        expect(container.querySelectorAll(".kaghaz-page-break-spacer").length).toBeGreaterThanOrEqual(9);
      },
      { timeout: 2000 },
    );

    // Wait past debounce window to confirm pagination stays completely quiescent
    await new Promise((resolve) => setTimeout(resolve, 350));

    const dispatchesAfterLoad =
      (storageMap.kaghazPagination?.dispatchCount ?? 0) - dispatchesBeforeLoad;
    expect(dispatchesAfterLoad).toBeGreaterThanOrEqual(1);
    expect(dispatchesAfterLoad).toBeLessThanOrEqual(2);
  });

  it("time-slices a 300-page document (1550 blocks + 250 lazy images) without crashing or hanging", async () => {
    let editorInstance: Editor | null = null;
    const progressEvents: PaginationProgressPayload[] = [];

    const { container, getByTestId } = render(
      <StrictMode>
        <KaghazEditor
          onEditorReady={(ed) => {
            editorInstance = ed;
          }}
          onPaginationProgress={(p) => {
            progressEvents.push(p);
          }}
        />
      </StrictMode>,
    );

    await waitFor(() => {
      expect(editorInstance).not.toBeNull();
    });

    const pngUri =
      "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

    // 1,550 top-level blocks including 250 tall images (~15,000twips = 1000px) -> 250+ pages
    const blocks = Array.from({ length: 1550 }, (_, idx) => {
      if (idx % 6 === 5 && idx / 6 < 250) {
        return {
          type: "paragraph",
          content: [
            {
              type: "image",
              attrs: {
                src: pngUri,
                mimeType: "image/png",
                widthTwips: 6000,
                heightTwips: 13500, // 900px tall
                alt: `Heavy Figure ${idx + 1}`,
              },
            },
          ],
        };
      }
      return {
        type: "paragraph",
        content: [{ type: "text", text: `Chapter line #${idx + 1}` }],
      };
    });

    const storageMap = editorInstance!.storage as unknown as {
      kaghazPagination?: PaginationStorage;
    };
    const dispatchesBefore = storageMap.kaghazPagination?.dispatchCount ?? 0;

    editorInstance!.commands.setContent({
      type: "doc",
      content: blocks,
    });

    const realImgs = container.querySelectorAll<HTMLImageElement>(
      ".ProseMirror img:not(.ProseMirror-separator)",
    );
    expect(realImgs.length).toBe(250);
    expect(realImgs[0].getAttribute("loading")).toBe("lazy");
    expect(realImgs[0].getAttribute("decoding")).toBe("async");
    expect(realImgs[0].getAttribute("width")).toBe("400");
    expect(realImgs[0].getAttribute("height")).toBe("900");

    // Images with explicit heightTwips must NOT trigger redundant re-measure storms on `load`
    realImgs.forEach((img) => {
      img.dispatchEvent(new Event("load", { bubbles: false }));
    });

    await waitFor(
      () => {
        const sheet = getByTestId("kaghaz-page-sheet");
        const totalPages = Number(sheet.getAttribute("data-total-pages") ?? "1");
        expect(totalPages).toBeGreaterThanOrEqual(250);
        expect(sheet.getAttribute("data-heavy-doc")).toBe("true");
        expect(progressEvents.some((p) => !p.done && p.scannedBlocks < p.totalBlocks)).toBe(
          true,
        );
        expect(progressEvents.some((p) => p.done && p.scannedBlocks === 1550)).toBe(true);
      },
      { timeout: 6000 },
    );

    const totalDispatches =
      (storageMap.kaghazPagination?.dispatchCount ?? 0) - dispatchesBefore;
    expect(totalDispatches).toBeLessThanOrEqual(2);
  }, 10000);
});
