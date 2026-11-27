// @vitest-environment jsdom
import { Editor } from "@tiptap/core";
import { describe, expect, it } from "vitest";
import { astToTipTap } from "../bridge/astToTipTap";
import { tipTapToAst } from "../bridge/tipTapToAst";
import {
  detectDirection,
  findFirstStrongDirection,
} from "../editor/bidi/detectDirection";
import { createKaghazExtensions } from "../editor/extensions";
import {
  KAGHAZ_SCHEMA_VERSION,
  type BorderSpec,
  type KaghazDocument,
  type ParagraphStyle,
} from "../types/ast";

function createDefaultStyle(
  overrides: Partial<ParagraphStyle> = {},
): ParagraphStyle {
  return {
    direction: "auto",
    alignment: "start",
    spacing: {
      beforeTwips: 0,
      afterTwips: 160,
      line: { mode: "multiple", factor: 1.15 },
    },
    indent: {
      startTwips: 0,
      endTwips: 0,
      firstLineTwips: 0,
    },
    ...overrides,
  };
}

function roundtripViaHeadlessEditor(doc: KaghazDocument): KaghazDocument {
  const tipTapContent = astToTipTap(doc);
  const editor = new Editor({
    extensions: createKaghazExtensions(),
    content: tipTapContent,
  });
  try {
    const editorJson = editor.getJSON();
    return tipTapToAst(editorJson, doc);
  } finally {
    editor.destroy();
  }
}

const SCHEMA_CONTRACT_SAMPLE_DOC: KaghazDocument = {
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

describe("BiDi & Bridge Headless TipTap Round-Trip QA", () => {
  it("round-trips SCHEMA_CONTRACT.md §4 AST through astToTipTap -> Editor -> tipTapToAst", () => {
    const result = roundtripViaHeadlessEditor(SCHEMA_CONTRACT_SAMPLE_DOC);
    expect(result).toEqual(SCHEMA_CONTRACT_SAMPLE_DOC);
  });

  it("round-trips multi-level persian & decimal lists, merged bidiVisual tables, hyperlinks, HardBreak, Tab, and multi-sections", () => {
    const border: BorderSpec = {
      style: "single",
      sizeEighthPt: 4,
      color: "#CBD5E1",
    };

    const complexDoc: KaghazDocument = {
      schemaVersion: KAGHAZ_SCHEMA_VERSION,
      metadata: {
        title: "سند جامع آزمایشی",
        author: "Hydrogen",
        language: "fa-IR",
      },
      sections: [
        {
          id: "sec-rtl",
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
              type: "paragraph",
              id: "blk-inlines",
              style: createDefaultStyle({ direction: "rtl" }),
              inlines: [
                {
                  type: "text",
                  text: "من با واژه‌پرداز می‌روم",
                  style: {
                    csFontFamily: "Vazirmatn",
                    fontSizePt: 13,
                    direction: "rtl",
                  },
                },
                { type: "tab" },
                { type: "hardBreak" },
                {
                  type: "hyperlink",
                  href: "https://kaghaz.dev",
                  tooltip: "وب‌سایت کاغذ",
                  runs: [
                    {
                      text: "Kaghaz",
                      style: {
                        underline: "single",
                        color: "#2563EB",
                        fontFamily: "Inter",
                        direction: "ltr",
                      },
                    },
                  ],
                },
              ],
            },
            {
              type: "list",
              id: "lst-persian",
              listId: "num-fa-1",
              kind: "ordered",
              numberFormat: "persian",
              startIndex: 1,
              direction: "rtl",
              items: [
                {
                  id: "li-fa-1",
                  paragraphStyle: createDefaultStyle({ direction: "rtl" }),
                  inlines: [
                    {
                      type: "text",
                      text: "بند اول فارسی",
                      style: { csFontFamily: "Vazirmatn" },
                    },
                  ],
                  children: [
                    {
                      type: "list",
                      id: "lst-decimal-sub",
                      listId: "num-dec-2",
                      kind: "ordered",
                      numberFormat: "decimal",
                      startIndex: 3,
                      direction: "ltr",
                      items: [
                        {
                          id: "li-dec-1",
                          paragraphStyle: createDefaultStyle({
                            direction: "ltr",
                          }),
                          inlines: [
                            {
                              type: "text",
                              text: "Nested decimal sub-item",
                              style: { fontFamily: "Inter" },
                            },
                          ],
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
              id: "tbl-bidi",
              props: {
                bidiVisual: true,
                alignment: "center",
                columnWidthsTwips: [3000, 3000, 3000],
                borders: {
                  top: border,
                  right: border,
                  bottom: border,
                  left: border,
                  insideHorizontal: border,
                  insideVertical: border,
                },
              },
              rows: [
                {
                  id: "row-1",
                  isHeader: true,
                  heightTwips: 480,
                  cells: [
                    {
                      id: "cell-11",
                      isHeader: true,
                      colSpan: 2,
                      rowSpan: 1,
                      widthTwips: 6000,
                      verticalAlign: "center",
                      backgroundColor: "#F1F5F9",
                      paddingTwips: {
                        topTwips: 80,
                        rightTwips: 100,
                        bottomTwips: 80,
                        leftTwips: 100,
                      },
                      blocks: [
                        {
                          type: "paragraph",
                          id: "cp-11",
                          style: createDefaultStyle({ direction: "rtl" }),
                          inlines: [
                            {
                              type: "text",
                              text: "سرستون ادغام‌شده",
                              style: { bold: true, csFontFamily: "Vazirmatn" },
                            },
                          ],
                        },
                      ],
                    },
                    {
                      id: "cell-12",
                      isHeader: true,
                      colSpan: 1,
                      rowSpan: 2,
                      widthTwips: 3000,
                      verticalAlign: "top",
                      backgroundColor: "#E2E8F0",
                      blocks: [
                        {
                          type: "paragraph",
                          id: "cp-12",
                          style: createDefaultStyle({ direction: "rtl" }),
                          inlines: [
                            {
                              type: "text",
                              text: "عمودی",
                              style: { csFontFamily: "Vazirmatn" },
                            },
                          ],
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
                      id: "cell-21",
                      isHeader: false,
                      colSpan: 1,
                      rowSpan: 1,
                      widthTwips: 3000,
                      blocks: [
                        {
                          type: "paragraph",
                          id: "cp-21",
                          style: createDefaultStyle({ direction: "rtl" }),
                          inlines: [
                            {
                              type: "text",
                              text: "سلول ۱",
                              style: {},
                            },
                          ],
                        },
                      ],
                    },
                    {
                      id: "cell-22",
                      isHeader: false,
                      colSpan: 1,
                      rowSpan: 1,
                      widthTwips: 3000,
                      blocks: [
                        {
                          type: "paragraph",
                          id: "cp-22",
                          style: createDefaultStyle({ direction: "rtl" }),
                          inlines: [
                            {
                              type: "text",
                              text: "سلول ۲",
                              style: {},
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
        },
        {
          id: "sec-ltr-landscape",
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
              id: "blk-s2",
              style: createDefaultStyle({ direction: "ltr" }),
              inlines: [
                {
                  type: "text",
                  text: "Landscape Letter Section",
                  style: { fontFamily: "Inter", direction: "ltr" },
                },
              ],
            },
          ],
        },
      ],
    };

    const result = roundtripViaHeadlessEditor(complexDoc);
    expect(result).toEqual(complexDoc);
  });

  it("evaluates UAX #9 detectDirection and findFirstStrongDirection edge cases", () => {
    expect(detectDirection("1. سلام دنیا")).toBe("rtl");
    expect(detectDirection("2026 - Project Kaghaz")).toBe("ltr");
    expect(detectDirection("«نرم‌افزار Kaghaz»")).toBe("rtl");
    expect(detectDirection("۱۲۳۴ - Hello")).toBe("ltr");
    expect(detectDirection("۱۲۳۴ - سلام")).toBe("rtl");

    // Neutral & ZWNJ/ZWJ-only inputs
    expect(findFirstStrongDirection("\u200c\u200d   --- 1234 ۱۲۳۴")).toBeNull();
    expect(detectDirection("\u200c\u200d   --- 1234", "rtl")).toBe("rtl");
    expect(detectDirection("\u200c\u200d   --- 1234", "ltr")).toBe("ltr");
    expect(detectDirection("\u200cسلام")).toBe("rtl");

    // Explicit LRM (U+200E) and RLM (U+200F) overrides
    expect(detectDirection("\u200eسلام دنیا")).toBe("ltr");
    expect(detectDirection("\u200fHello world")).toBe("rtl");
  });
});
