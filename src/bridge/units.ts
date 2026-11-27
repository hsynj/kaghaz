import type { PageOrientation, PageSizePreset } from "../types/ast";

export const TWIPS_PER_INCH = 1440;
export const TWIPS_PER_PT = 20;
export const TWIPS_PER_CSS_PX = 15;
export const MM_PER_INCH = 25.4;

export const A4_WIDTH_TWIPS = 11906;
export const A4_HEIGHT_TWIPS = 16838;

export const LETTER_WIDTH_TWIPS = 12240;
export const LETTER_HEIGHT_TWIPS = 15840;

export const LEGAL_WIDTH_TWIPS = 12240;
export const LEGAL_HEIGHT_TWIPS = 20160;

export interface PageDimensionsTwips {
  widthTwips: number;
  heightTwips: number;
}

const PRESET_PORTRAIT_DIMENSIONS: Record<
  Exclude<PageSizePreset, "custom">,
  PageDimensionsTwips
> = {
  a4: { widthTwips: A4_WIDTH_TWIPS, heightTwips: A4_HEIGHT_TWIPS },
  letter: { widthTwips: LETTER_WIDTH_TWIPS, heightTwips: LETTER_HEIGHT_TWIPS },
  legal: { widthTwips: LEGAL_WIDTH_TWIPS, heightTwips: LEGAL_HEIGHT_TWIPS },
};

/** Converts twips to CSS pixels at 96 DPI (1 CSS px = 15 twips). */
export function twipsToPx(twips: number): number {
  return twips / TWIPS_PER_CSS_PX;
}

/** Converts CSS pixels at 96 DPI to integer twips. */
export function pxToTwips(px: number): number {
  return Math.round(px * TWIPS_PER_CSS_PX);
}

/** Converts twips to millimeters (1 inch = 25.4 mm = 1440 twips). */
export function twipsToMm(twips: number): number {
  return (twips / TWIPS_PER_INCH) * MM_PER_INCH;
}

/** Converts millimeters to integer twips. */
export function mmToTwips(mm: number): number {
  return Math.round((mm / MM_PER_INCH) * TWIPS_PER_INCH);
}

/** Converts twips to typographic points (1 pt = 20 twips). */
export function twipsToPt(twips: number): number {
  return twips / TWIPS_PER_PT;
}

/** Converts typographic points to integer twips. */
export function ptToTwips(pt: number): number {
  return Math.round(pt * TWIPS_PER_PT);
}

/** Converts OOXML half-points (e.g. w:sz="24") to points (12 pt). */
export function halfPointsToPt(halfPoints: number): number {
  return halfPoints / 2;
}

/** Converts points to OOXML integer half-points. */
export function ptToHalfPoints(pt: number): number {
  return Math.round(pt * 2);
}

/**
 * Resolves effective page width and height in twips for a paper preset and
 * orientation, swapping width and height when orientation is `"landscape"`.
 * For `"custom"`, preserves provided `customDimensions` if supplied, otherwise
 * falls back to A4 dimensions oriented per `orientation`.
 */
export function getPageDimensionsTwips(
  preset: PageSizePreset,
  orientation: PageOrientation,
  customDimensions?: PageDimensionsTwips,
): PageDimensionsTwips {
  if (preset === "custom" && customDimensions) {
    return {
      widthTwips: customDimensions.widthTwips,
      heightTwips: customDimensions.heightTwips,
    };
  }

  const base =
    preset === "custom"
      ? PRESET_PORTRAIT_DIMENSIONS.a4
      : PRESET_PORTRAIT_DIMENSIONS[preset];

  if (orientation === "landscape") {
    return {
      widthTwips: base.heightTwips,
      heightTwips: base.widthTwips,
    };
  }

  return { ...base };
}
