// ============================================================================
// Kaghaz Canonical Document AST — Schema Version 1
// Target file: src/types/ast.ts
// ============================================================================

export const KAGHAZ_SCHEMA_VERSION = 1 as const;

/** Normalized 6-digit RGB hex string with leading '#', e.g. "#1E293B" */
export type HexColor = string;

/** Paragraph, section, list, or inline run base text direction */
export type TextDirection = "ltr" | "rtl" | "auto";

/**
 * Logical ("start" | "end") and physical ("left" | "right") alignments.
 * Default is "start" (renders right-aligned when direction resolves to RTL,
 * left-aligned when direction resolves to LTR).
 */
export type TextAlignment =
  | "start"
  | "center"
  | "end"
  | "left"
  | "right"
  | "justify";

// ----------------------------------------------------------------------------
// 1.1 Document Root & Metadata
// ----------------------------------------------------------------------------

export interface KaghazDocument {
  schemaVersion: number; // Always 1 in Phase 1
  metadata: DocumentMetadata;
  sections: Section[]; // Must contain at least 1 Section
}

export interface DocumentMetadata {
  title?: string;
  author?: string;
  subject?: string;
  description?: string;
  language?: string; // BCP-47 primary tag, e.g. "fa-IR" or "en-US"
  createdAt?: string; // ISO-8601 UTC timestamp (dcterms:created)
  modifiedAt?: string; // ISO-8601 UTC timestamp (dcterms:modified)
}

// ----------------------------------------------------------------------------
// 1.2 Sections & Page Setup
// ----------------------------------------------------------------------------

export type PageSizePreset = "a4" | "letter" | "legal" | "custom";
export type PageOrientation = "portrait" | "landscape";
export type PageNumberFormat = "decimal" | "persian";

export interface PageMargins {
  topTwips: number; // Default: 1440 (1 inch / 25.4mm)
  rightTwips: number; // Default: 1440
  bottomTwips: number; // Default: 1440
  leftTwips: number; // Default: 1440
  headerTwips: number; // Default: 720 (0.5 inch)
  footerTwips: number; // Default: 720 (0.5 inch)
}

export interface PageSetup {
  preset: PageSizePreset;
  orientation: PageOrientation;
  /**
   * Effective page width & height in twips (already swapped if landscape).
   * A4 Portrait:     widthTwips = 11906, heightTwips = 16838
   * Letter Portrait: widthTwips = 12240, heightTwips = 15840
   */
  widthTwips: number;
  heightTwips: number;
  margins: PageMargins;
  /** Section-level default direction (maps to <w:bidi/> inside <w:sectPr>) */
  defaultDirection: TextDirection;
  headerText?: string;
  footerText?: string;
  showPageNumbers?: boolean;
  pageNumberFormat?: PageNumberFormat;
}

export interface Section {
  id: string;
  pageSetup: PageSetup;
  blocks: BlockNode[];
}

// ----------------------------------------------------------------------------
// 1.3 Block Nodes (Discriminated Union on `type`)
// ----------------------------------------------------------------------------

export type BlockNode =
  | ParagraphBlock
  | HeadingBlock
  | ListBlock
  | TableBlock;

export type LineSpacing =
  | { mode: "multiple"; factor: number } // e.g. 1.15 -> OOXML w:line="276" w:lineRule="auto"
  | { mode: "exact"; twips: number } // -> OOXML w:line="{twips}" w:lineRule="exact"
  | { mode: "atLeast"; twips: number }; // -> OOXML w:line="{twips}" w:lineRule="atLeast"

export interface ParagraphSpacing {
  beforeTwips: number; // Default: 0
  afterTwips: number; // Default: 160 (8pt)
  line: LineSpacing; // Default: { mode: "multiple", factor: 1.15 }
}

export interface ParagraphIndent {
  /** Logical start indent (maps to w:start / w:left depending on OOXML version) */
  startTwips: number; // Default: 0
  /** Logical end indent (maps to w:end / w:right) */
  endTwips: number; // Default: 0
  /** Positive = first-line indent (w:firstLine); Negative = hanging indent (w:hanging) */
  firstLineTwips: number; // Default: 0
}

export interface ParagraphStyle {
  direction: TextDirection; // Default: "auto" (or inherited from Section)
  alignment: TextAlignment; // Default: "start"
  spacing: ParagraphSpacing;
  indent: ParagraphIndent;
  keepNext?: boolean; // Maps to <w:keepNext/>
  keepLines?: boolean; // Maps to <w:keepLines/>
  pageBreakBefore?: boolean; // Maps to <w:pageBreakBefore/>
}

export interface ParagraphBlock {
  type: "paragraph";
  id: string;
  style: ParagraphStyle;
  inlines: InlineNode[];
}

// ----------------------------------------------------------------------------
// 1.4 Headings (H1 - H6)
// ----------------------------------------------------------------------------

export type HeadingLevel = 1 | 2 | 3 | 4 | 5 | 6;

export interface HeadingBlock {
  type: "heading";
  id: string;
  level: HeadingLevel;
  style: ParagraphStyle;
  inlines: InlineNode[];
}

// ----------------------------------------------------------------------------
// 1.5 Lists (Ordered & Bullet, Multi-Level 0..8)
// ----------------------------------------------------------------------------

export type ListKind = "bullet" | "ordered";

export type ListNumberFormat =
  | "decimal" // 1, 2, 3
  | "persian" // ۱, ۲, ۳ (Persian / Eastern Arabic-Indic numerals)
  | "lowerLetter" // a, b, c
  | "upperLetter" // A, B, C
  | "lowerRoman" // i, ii, iii
  | "upperRoman"; // I, II, III

export interface ListItem {
  id: string;
  paragraphStyle: ParagraphStyle;
  inlines: InlineNode[];
  /** Nested sub-lists (OOXML w:ilvl 1..8) */
  children: ListBlock[];
}

export interface ListBlock {
  type: "list";
  id: string;
  /** Logical numbering group identifier (maps to OOXML w:numId) */
  listId: string;
  kind: ListKind;
  numberFormat?: ListNumberFormat; // Present when kind === "ordered" (default "decimal")
  startIndex?: number; // Starting number for ordered lists (default 1)
  direction: TextDirection;
  items: ListItem[];
}

// ----------------------------------------------------------------------------
// 1.6 Tables
// ----------------------------------------------------------------------------

export type BorderStyle =
  | "none"
  | "single"
  | "double"
  | "dashed"
  | "dotted";

export interface BorderSpec {
  style: BorderStyle;
  /** Width in eighths of a point (OOXML w:sz: 4 = 0.5pt, 8 = 1pt) */
  sizeEighthPt: number;
  color: HexColor;
}

export interface TableBorders {
  top?: BorderSpec;
  right?: BorderSpec;
  bottom?: BorderSpec;
  left?: BorderSpec;
  insideHorizontal?: BorderSpec;
  insideVertical?: BorderSpec;
}

export interface CellBorders {
  top?: BorderSpec;
  right?: BorderSpec;
  bottom?: BorderSpec;
  left?: BorderSpec;
}

export interface CellPadding {
  topTwips: number;
  rightTwips: number;
  bottomTwips: number;
  leftTwips: number;
}

export type VerticalAlignment = "top" | "center" | "bottom";

export interface TableProps {
  /**
   * When true, Column 0 renders on the RIGHT side of the page
   * (maps to <w:bidiVisual/> inside <w:tblPr>). Crucial for Persian/Arabic tables.
   */
  bidiVisual: boolean;
  alignment: TextAlignment; // Table horizontal placement on page (default "start")
  /** Explicit column grid widths in twips (maps to <w:tblGrid><w:gridCol w:w="..."/>) */
  columnWidthsTwips: number[];
  borders?: TableBorders;
}

export interface TableCell {
  id: string;
  isHeader: boolean;
  colSpan: number; // Default 1 (maps to w:gridSpan)
  rowSpan: number; // Default 1 (maps to w:vMerge restart/continue)
  widthTwips?: number; // Maps to w:tcW
  verticalAlign?: VerticalAlignment;
  backgroundColor?: HexColor; // Maps to w:shd w:fill
  borders?: CellBorders;
  paddingTwips?: CellPadding;
  /** Must contain >= 1 BlockNode (typically ParagraphBlock) per ECMA-376 */
  blocks: BlockNode[];
}

export interface TableRow {
  id: string;
  isHeader: boolean; // Maps to <w:tblHeader/>
  heightTwips?: number; // Maps to <w:trHeight/>
  cells: TableCell[];
}

export interface TableBlock {
  type: "table";
  id: string;
  props: TableProps;
  rows: TableRow[];
}

// ----------------------------------------------------------------------------
// 1.7 Inline Nodes, Hyperlinks & Text Runs
// ----------------------------------------------------------------------------

export type InlineNode =
  | TextRun
  | HyperlinkInline
  | ImageInline
  | HardBreakInline
  | TabInline;

export type UnderlineStyle = "none" | "single" | "double" | "dotted" | "wave";

export type ScriptPosition = "normal" | "superscript" | "subscript";

export interface TextRunStyle {
  bold?: boolean; // Emits <w:b/> + <w:bCs/>
  italic?: boolean; // Emits <w:i/> + <w:iCs/>
  underline?: UnderlineStyle; // Emits <w:u w:val="..."/>
  strikethrough?: boolean; // Emits <w:strike/>
  script?: ScriptPosition; // Emits <w:vertAlign/>
  color?: HexColor; // Foreground text color (<w:color/>)
  backgroundColor?: HexColor; // Shading/highlight color (<w:shd/> / <w:highlight/>)
  /** Primary / Latin font family (<w:rFonts w:ascii w:hAnsi/>) */
  fontFamily?: string;
  /** Complex Script (Persian/Arabic) font family (<w:rFonts w:cs/>); falls back to fontFamily if omitted */
  csFontFamily?: string;
  /** Font size in points, e.g. 12 or 14.5 (<w:sz/> + <w:szCs/> in half-points) */
  fontSizePt?: number;
  /** Explicit inline BiDi override (<w:rtl/> when "rtl") */
  direction?: TextDirection;
}

export interface TextRunData {
  text: string;
  style: TextRunStyle;
}

export interface TextRun extends TextRunData {
  type: "text";
}

/** Inline external/internal hyperlink (<w:hyperlink r:id="..."><w:r>...</w:r></w:hyperlink>) */
export interface HyperlinkInline {
  type: "hyperlink";
  href: string; // Target URI stored in word/_rels/document.xml.rels
  tooltip?: string; // Optional w:tooltip attribute
  runs: TextRunData[]; // Styled text runs inside the hyperlink
}

/** Inline embedded raster image (<w:drawing><wp:inline>...</wp:inline></w:drawing>) */
export interface ImageInline {
  type: "image";
  dataUri: string;
  mimeType: string;
  widthTwips?: number;
  heightTwips?: number;
  alt?: string;
}

export interface HardBreakInline {
  type: "hardBreak"; // Maps to <w:br/>
}

export interface TabInline {
  type: "tab"; // Maps to <w:tab/>
}
