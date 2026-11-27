export type ResolvedDirection = "ltr" | "rtl";

function isNeutralInArabicBlock(cp: number): boolean {
  // Arabic comma, semicolon, question mark, percent/decimal/thousands/star
  if (
    cp === 0x060c ||
    cp === 0x061b ||
    cp === 0x061f ||
    (cp >= 0x066a && cp <= 0x066d)
  ) {
    return true;
  }
  // Arabic-Indic digits (U+0660..U+0669) and Extended Arabic-Indic / Persian digits (U+06F0..U+06F9)
  if ((cp >= 0x0660 && cp <= 0x0669) || (cp >= 0x06f0 && cp <= 0x06f9)) {
    return true;
  }
  // Arabic combining marks / harakat (U+064B..U+065F, U+0670)
  if ((cp >= 0x064b && cp <= 0x065f) || cp === 0x0670) {
    return true;
  }
  return false;
}

function isStrongRtlCodePoint(cp: number): boolean {
  // Explicit Right-To-Left Mark (RLM) or Arabic Letter Mark (ALM)
  if (cp === 0x200f || cp === 0x061c) {
    return true;
  }
  // Hebrew block
  if (cp >= 0x0590 && cp <= 0x05ff) {
    return true;
  }
  // Arabic / Persian block (excluding weak digits, punctuation, and combining marks)
  if (cp >= 0x0600 && cp <= 0x06ff) {
    return !isNeutralInArabicBlock(cp);
  }
  // Arabic Supplement & Arabic Extended-A
  if ((cp >= 0x0750 && cp <= 0x077f) || (cp >= 0x08a0 && cp <= 0x08ff)) {
    return true;
  }
  // Arabic Presentation Forms-A and Forms-B (excluding U+FEFF BOM)
  if ((cp >= 0xfb50 && cp <= 0xfdff) || (cp >= 0xfe70 && cp <= 0xfefc)) {
    return true;
  }
  return false;
}

function isStrongLtrCodePoint(cp: number): boolean {
  // Explicit Left-To-Right Mark (LRM)
  if (cp === 0x200e) {
    return true;
  }
  // Basic Latin ASCII letters
  if ((cp >= 0x0041 && cp <= 0x005a) || (cp >= 0x0061 && cp <= 0x007a)) {
    return true;
  }
  // Latin-1 Supplement letters & Latin Extended-A/B (excluding × U+00D7 and ÷ U+00F7)
  if (
    (cp >= 0x00c0 && cp <= 0x00d6) ||
    (cp >= 0x00d8 && cp <= 0x00f6) ||
    (cp >= 0x00f8 && cp <= 0x024f)
  ) {
    return true;
  }
  // Latin Extended Additional
  if (cp >= 0x1e00 && cp <= 0x1eff) {
    return true;
  }
  // Greek & Coptic (excluding neutral symbols U+037E, U+0387)
  if (cp >= 0x0370 && cp <= 0x03ff) {
    return cp !== 0x037e && cp !== 0x0387;
  }
  // Cyrillic
  if (cp >= 0x0400 && cp <= 0x04ff) {
    return true;
  }
  return false;
}

/**
 * UAX #9 first-strong directional character scanner.
 * Skips neutral punctuation, whitespace, ZWNJ (U+200C), ZWJ (U+200D), and digits
 * to locate the first strong LTR or RTL code point.
 */
export function findFirstStrongDirection(text: string): ResolvedDirection | null {
  for (const ch of text) {
    const cp = ch.codePointAt(0);
    if (cp === undefined) {
      continue;
    }
    // Explicitly skip ZWNJ (U+200C) and ZWJ (U+200D)
    if (cp === 0x200c || cp === 0x200d) {
      continue;
    }
    if (isStrongRtlCodePoint(cp)) {
      return "rtl";
    }
    if (isStrongLtrCodePoint(cp)) {
      return "ltr";
    }
  }
  return null;
}

/**
 * Resolves effective paragraph/inline direction via UAX #9 first-strong rule,
 * returning `fallback` when the input contains only neutral characters.
 */
export function detectDirection(
  text: string,
  fallback: ResolvedDirection = "ltr",
): ResolvedDirection {
  return findFirstStrongDirection(text) ?? fallback;
}
