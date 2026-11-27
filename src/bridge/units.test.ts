import { describe, expect, it } from "vitest";
import {
  A4_HEIGHT_TWIPS,
  A4_WIDTH_TWIPS,
  LEGAL_HEIGHT_TWIPS,
  LEGAL_WIDTH_TWIPS,
  LETTER_HEIGHT_TWIPS,
  LETTER_WIDTH_TWIPS,
  TWIPS_PER_CSS_PX,
  TWIPS_PER_INCH,
  TWIPS_PER_PT,
  getPageDimensionsTwips,
  halfPointsToPt,
  mmToTwips,
  ptToHalfPoints,
  ptToTwips,
  pxToTwips,
  twipsToMm,
  twipsToPt,
  twipsToPx,
} from "./units";

describe("units constants", () => {
  it("exposes exact canonical OOXML and 96-DPI constants", () => {
    expect(TWIPS_PER_INCH).toBe(1440);
    expect(TWIPS_PER_PT).toBe(20);
    expect(TWIPS_PER_CSS_PX).toBe(15);

    expect(A4_WIDTH_TWIPS).toBe(11906);
    expect(A4_HEIGHT_TWIPS).toBe(16838);
    expect(LETTER_WIDTH_TWIPS).toBe(12240);
    expect(LETTER_HEIGHT_TWIPS).toBe(15840);
    expect(LEGAL_WIDTH_TWIPS).toBe(12240);
    expect(LEGAL_HEIGHT_TWIPS).toBe(20160);
  });
});

describe("twips <-> px conversions", () => {
  it("converts A4 Portrait twips to exact 96-DPI CSS pixels", () => {
    expect(twipsToPx(A4_WIDTH_TWIPS)).toBeCloseTo(793.733333, 5);
    expect(twipsToPx(A4_HEIGHT_TWIPS)).toBeCloseTo(1122.533333, 5);
  });

  it("converts US Letter Portrait twips to exact CSS pixels (816px × 1056px)", () => {
    expect(twipsToPx(LETTER_WIDTH_TWIPS)).toBe(816);
    expect(twipsToPx(LETTER_HEIGHT_TWIPS)).toBe(1056);
  });

  it("converts 1-inch margins (1440 twips) to 96px and round-trips", () => {
    expect(twipsToPx(1440)).toBe(96);
    expect(pxToTwips(96)).toBe(1440);
    expect(pxToTwips(twipsToPx(A4_WIDTH_TWIPS))).toBe(A4_WIDTH_TWIPS);
    expect(pxToTwips(twipsToPx(A4_HEIGHT_TWIPS))).toBe(A4_HEIGHT_TWIPS);
  });
});

describe("twips <-> mm conversions", () => {
  it("converts 1 inch (1440 twips) to 25.4mm and back", () => {
    expect(twipsToMm(TWIPS_PER_INCH)).toBeCloseTo(25.4, 6);
    expect(mmToTwips(25.4)).toBe(TWIPS_PER_INCH);
  });

  it("maps standard A4 210mm × 297mm accurately to canonical A4 twips", () => {
    expect(mmToTwips(210)).toBe(A4_WIDTH_TWIPS);
    expect(mmToTwips(297)).toBe(A4_HEIGHT_TWIPS);
    expect(twipsToMm(A4_WIDTH_TWIPS)).toBeCloseTo(210, 1);
    expect(twipsToMm(A4_HEIGHT_TWIPS)).toBeCloseTo(297, 1);
  });
});

describe("twips <-> pt and half-points conversions", () => {
  it("converts between twips and points", () => {
    expect(twipsToPt(160)).toBe(8);
    expect(twipsToPt(240)).toBe(12);
    expect(ptToTwips(12)).toBe(240);
    expect(ptToTwips(14.5)).toBe(290);
  });

  it("converts between points and OOXML half-points", () => {
    expect(halfPointsToPt(24)).toBe(12);
    expect(halfPointsToPt(29)).toBe(14.5);
    expect(ptToHalfPoints(12)).toBe(24);
    expect(ptToHalfPoints(14.5)).toBe(29);
    expect(ptToHalfPoints(10.25)).toBe(21);
  });
});

describe("getPageDimensionsTwips", () => {
  it("returns portrait dimensions for A4, Letter, and Legal", () => {
    expect(getPageDimensionsTwips("a4", "portrait")).toEqual({
      widthTwips: 11906,
      heightTwips: 16838,
    });
    expect(getPageDimensionsTwips("letter", "portrait")).toEqual({
      widthTwips: 12240,
      heightTwips: 15840,
    });
    expect(getPageDimensionsTwips("legal", "portrait")).toEqual({
      widthTwips: 12240,
      heightTwips: 20160,
    });
  });

  it("swaps width and height for landscape orientation", () => {
    expect(getPageDimensionsTwips("a4", "landscape")).toEqual({
      widthTwips: 16838,
      heightTwips: 11906,
    });
    expect(getPageDimensionsTwips("letter", "landscape")).toEqual({
      widthTwips: 15840,
      heightTwips: 12240,
    });
    expect(getPageDimensionsTwips("legal", "landscape")).toEqual({
      widthTwips: 20160,
      heightTwips: 12240,
    });
  });

  it("preserves explicit custom dimensions when provided", () => {
    expect(
      getPageDimensionsTwips("custom", "portrait", {
        widthTwips: 9000,
        heightTwips: 12000,
      }),
    ).toEqual({
      widthTwips: 9000,
      heightTwips: 12000,
    });
  });
});
