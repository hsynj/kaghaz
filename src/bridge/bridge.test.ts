// @vitest-environment jsdom
import { Editor } from "@tiptap/core";
import { describe, expect, it } from "vitest";
import { createKaghazExtensions } from "../editor/extensions";
import { KAGHAZ_SCHEMA_VERSION, type KaghazDocument } from "../types/ast";
import { astToTipTap } from "./astToTipTap";
import { tipTapToAst } from "./tipTapToAst";

const SCHEMA_CONTRACT_MIXED_DOC: KaghazDocument = {
  schemaVersion: KAGHAZ_SCHEMA_VERSION,
  metadata: {
    title: "گزارش معماری کاغذ",
    author: "Ho3yn",
    language: "fa-IR",
  },
  sections: [
    {
      id: "sec-1",
      pageSetup: {
        preset: "a4",
        orientation: "portrait",
        widthTwips: 11906,
        heightTwips: 16838,
        margins: {
          topTwips: 1440,
          rightTwips: 1440,
          bottomTwips: 1440,
          leftTwips: 1440,
          headerTwips: 720,
          footerTwips: 720,
        },
        defaultDirection: "rtl",
      },
      blocks: [
        {
          type: "heading",
          id: "blk-1",
          level: 1,
          style: {
            direction: "rtl",
            alignment: "start",
            spacing: {
              beforeTwips: 240,
              afterTwips: 120,
              line: { mode: "multiple", factor: 1.2 },
            },
            indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
          },
          inlines: [
            {
              type: "text",
              text: "معرفی واژه‌پرداز Kaghaz",
              style: {
                bold: true,
                fontFamily: "Inter",
                csFontFamily: "Vazirmatn",
                fontSizePt: 18,
                color: "#0F172A",
              },
            },
          ],
        },
        {
          type: "paragraph",
          id: "blk-2",
          style: {
            direction: "rtl",
            alignment: "justify",
            spacing: {
              beforeTwips: 0,
              afterTwips: 160,
              line: { mode: "multiple", factor: 1.5 },
            },
            indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
          },
          inlines: [
            {
              type: "text",
              text: "پشتیبانی بومی از متن دوزبانه با موتور ",
              style: { csFontFamily: "Vazirmatn", fontSizePt: 12 },
            },
            {
              type: "text",
              text: "Rust + Tauri v2",
              style: {
                bold: true,
                fontFamily: "Inter",
                fontSizePt: 12,
                direction: "ltr",
              },
            },
            {
              type: "text",
              text: " و سازگاری کامل با استاندارد ",
              style: { csFontFamily: "Vazirmatn", fontSizePt: 12 },
            },
            {
              type: "hyperlink",
              href: "https://ecma-international.org/publications-and-standards/standards/ecma-376/",
              tooltip: "ECMA-376 Office Open XML",
              runs: [
                {
                  text: "OOXML",
                  style: {
                    underline: "single",
                    color: "#2563EB",
                    fontFamily: "Inter",
                    fontSizePt: 12,
                    direction: "ltr",
                  },
                },
              ],
            },
            {
              type: "text",
              text: ".",
              style: { csFontFamily: "Vazirmatn", fontSizePt: 12 },
            },
          ],
        },
      ],
    },
  ],
};

const RICH_LISTS_TABLES_DOC: KaghazDocument = {
  schemaVersion: 1,
  metadata: {
    title: "Complex Structures",
    language: "fa-IR",
  },
  sections: [
    {
      id: "sec-1",
      pageSetup: {
        preset: "letter",
        orientation: "landscape",
        widthTwips: 15840,
        heightTwips: 12240,
        margins: {
          topTwips: 720,
          rightTwips: 720,
          bottomTwips: 720,
          leftTwips: 720,
          headerTwips: 720,
          footerTwips: 720,
        },
        defaultDirection: "rtl",
      },
      blocks: [
        {
          type: "paragraph",
          id: "p-inline",
          style: {
            direction: "rtl",
            alignment: "start",
            spacing: {
              beforeTwips: 0,
              afterTwips: 160,
              line: { mode: "exact", twips: 320 },
            },
            indent: { startTwips: 120, endTwips: 0, firstLineTwips: 240 },
            pageBreakBefore: true,
          },
          inlines: [
            {
              type: "text",
              text: "می\u200cروم",
              style: {
                italic: true,
                strikethrough: true,
                underline: "double",
                script: "superscript",
                backgroundColor: "#FEF08A",
              },
            },
            { type: "tab" },
            { type: "hardBreak" },
            {
              type: "text",
              text: "H2O",
              style: { script: "subscript" },
            },
          ],
        },
        {
          type: "list",
          id: "lst-1",
          listId: "num-1",
          kind: "ordered",
          numberFormat: "persian",
          startIndex: 3,
          direction: "rtl",
          items: [
            {
              id: "li-1",
              paragraphStyle: {
                direction: "rtl",
                alignment: "start",
                spacing: {
                  beforeTwips: 0,
                  afterTwips: 80,
                  line: { mode: "multiple", factor: 1.15 },
                },
                indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
              },
              inlines: [{ type: "text", text: "مورد اول", style: {} }],
              children: [
                {
                  type: "list",
                  id: "lst-2",
                  listId: "num-2",
                  kind: "bullet",
                  direction: "rtl",
                  items: [
                    {
                      id: "li-2",
                      paragraphStyle: {
                        direction: "rtl",
                        alignment: "start",
                        spacing: {
                          beforeTwips: 0,
                          afterTwips: 80,
                          line: { mode: "multiple", factor: 1.15 },
                        },
                        indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
                      },
                      inlines: [{ type: "text", text: "زیرمورد", style: {} }],
                      children: [],
                    },
                  ],
                },
              ],
            },
          ],
        },
        {
          type: "table",
          id: "tbl-1",
          props: {
            bidiVisual: true,
            alignment: "center",
            columnWidthsTwips: [3000, 6000],
            borders: {
              top: { style: "single", sizeEighthPt: 8, color: "#0F172A" },
            },
          },
          rows: [
            {
              id: "row-1",
              isHeader: true,
              heightTwips: 480,
              cells: [
                {
                  id: "cell-1",
                  isHeader: true,
                  colSpan: 2,
                  rowSpan: 1,
                  widthTwips: 9000,
                  verticalAlign: "center",
                  backgroundColor: "#E2E8F0",
                  borders: {
                    bottom: { style: "double", sizeEighthPt: 6, color: "#334155" },
                  },
                  paddingTwips: {
                    topTwips: 100,
                    rightTwips: 140,
                    bottomTwips: 100,
                    leftTwips: 140,
                  },
                  blocks: [
                    {
                      type: "paragraph",
                      id: "cell-p-1",
                      style: {
                        direction: "rtl",
                        alignment: "center",
                        spacing: {
                          beforeTwips: 0,
                          afterTwips: 0,
                          line: { mode: "multiple", factor: 1.15 },
                        },
                        indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
                      },
                      inlines: [{ type: "text", text: "سرتیتر جدول", style: { bold: true } }],
                    },
                  ],
                },
              ],
            },
            {
              id: "row-2",
              isHeader: false,
              cells: [
                {
                  id: "cell-2",
                  isHeader: false,
                  colSpan: 1,
                  rowSpan: 1,
                  blocks: [
                    {
                      type: "paragraph",
                      id: "cell-p-2",
                      style: {
                        direction: "rtl",
                        alignment: "start",
                        spacing: {
                          beforeTwips: 0,
                          afterTwips: 0,
                          line: { mode: "multiple", factor: 1.15 },
                        },
                        indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
                      },
                      inlines: [{ type: "text", text: "ستون راست", style: {} }],
                    },
                  ],
                },
                {
                  id: "cell-3",
                  isHeader: false,
                  colSpan: 1,
                  rowSpan: 1,
                  blocks: [
                    {
                      type: "paragraph",
                      id: "cell-p-3",
                      style: {
                        direction: "ltr",
                        alignment: "start",
                        spacing: {
                          beforeTwips: 0,
                          afterTwips: 0,
                          line: { mode: "multiple", factor: 1.15 },
                        },
                        indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
                      },
                      inlines: [{ type: "text", text: "Left cell", style: {} }],
                    },
                  ],
                },
              ],
            },
          ],
        },
      ],
    },
  ],
};

describe("AST <-> TipTap bidirectional bridge", () => {
  it("round-trips SCHEMA_CONTRACT.md §4 mixed Persian/English document cleanly", () => {
    const tipTapJson = astToTipTap(SCHEMA_CONTRACT_MIXED_DOC);
    const roundTripped = tipTapToAst(tipTapJson, SCHEMA_CONTRACT_MIXED_DOC);
    expect(roundTripped).toEqual(SCHEMA_CONTRACT_MIXED_DOC);
  });

  it("round-trips nested Persian/bullet lists, tables, tabs, hardBreaks, and scripts", () => {
    const tipTapJson = astToTipTap(RICH_LISTS_TABLES_DOC);
    const roundTripped = tipTapToAst(tipTapJson, RICH_LISTS_TABLES_DOC);
    expect(roundTripped).toEqual(RICH_LISTS_TABLES_DOC);
  });

  it("round-trips losslessly through a live headless TipTap v3 Editor", () => {
    const editor = new Editor({
      extensions: createKaghazExtensions({ defaultFallbackDirection: "rtl" }),
      content: astToTipTap(SCHEMA_CONTRACT_MIXED_DOC),
    });

    const liveJson = editor.getJSON();
    const backToAst = tipTapToAst(liveJson, SCHEMA_CONTRACT_MIXED_DOC);
    editor.destroy();

    expect(backToAst).toEqual(SCHEMA_CONTRACT_MIXED_DOC);

    const richEditor = new Editor({
      extensions: createKaghazExtensions({ defaultFallbackDirection: "rtl" }),
      content: astToTipTap(RICH_LISTS_TABLES_DOC),
    });

    const richLiveJson = richEditor.getJSON();
    const richBackToAst = tipTapToAst(richLiveJson, RICH_LISTS_TABLES_DOC);
    richEditor.destroy();

    expect(richBackToAst).toEqual(RICH_LISTS_TABLES_DOC);
  });

  it("preserves multi-section documents via sectionBreak nodes", () => {
    const multiSectionDoc: KaghazDocument = {
      schemaVersion: 1,
      metadata: { title: "Multi-Section" },
      sections: [
        SCHEMA_CONTRACT_MIXED_DOC.sections[0],
        {
          id: "sec-2",
          pageSetup: {
            preset: "letter",
            orientation: "landscape",
            widthTwips: 15840,
            heightTwips: 12240,
            margins: {
              topTwips: 1440,
              rightTwips: 1440,
              bottomTwips: 1440,
              leftTwips: 1440,
              headerTwips: 720,
              footerTwips: 720,
            },
            defaultDirection: "ltr",
          },
          blocks: [
            {
              type: "paragraph",
              id: "sec2-p1",
              style: {
                direction: "ltr",
                alignment: "start",
                spacing: {
                  beforeTwips: 0,
                  afterTwips: 160,
                  line: { mode: "multiple", factor: 1.15 },
                },
                indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
              },
              inlines: [{ type: "text", text: "Section 2", style: {} }],
            },
          ],
        },
      ],
    };

    const editor = new Editor({
      extensions: createKaghazExtensions(),
      content: astToTipTap(multiSectionDoc),
    });
    const roundTripped = tipTapToAst(editor.getJSON(), multiSectionDoc);
    editor.destroy();

    expect(roundTripped).toEqual(multiSectionDoc);
  });

  it("round-trips embedded ImageInline nodes losslessly through TipTap Editor", () => {
    const pngDataUri =
      "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

    const imageDoc: KaghazDocument = {
      schemaVersion: 1,
      metadata: { title: "Image Bridge Test" },
      sections: [
        {
          id: "sec-img",
          pageSetup: SCHEMA_CONTRACT_MIXED_DOC.sections[0].pageSetup,
          blocks: [
            {
              type: "paragraph",
              id: "p-img",
              style: {
                direction: "rtl",
                alignment: "start",
                spacing: {
                  beforeTwips: 0,
                  afterTwips: 160,
                  line: { mode: "multiple", factor: 1.15 },
                },
                indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
              },
              inlines: [
                {
                  type: "text",
                  text: "نمودار: ",
                  style: { csFontFamily: "Vazirmatn" },
                },
                {
                  type: "image",
                  dataUri: pngDataUri,
                  mimeType: "image/png",
                  widthTwips: 2400,
                  heightTwips: 1800,
                  alt: "Sample PNG",
                },
              ],
            },
          ],
        },
      ],
    };

    const editor = new Editor({
      extensions: createKaghazExtensions({ defaultFallbackDirection: "rtl" }),
      content: astToTipTap(imageDoc),
    });
    const roundTripped = tipTapToAst(editor.getJSON(), imageDoc);
    editor.destroy();

    expect(roundTripped).toEqual(imageDoc);
  });
});
