# Kaghaz — Canonical AST & IPC Schema Contract (`SCHEMA_CONTRACT.md`)

This document defines the **exact, authoritative data contract** between the Rust Core (`src-tauri/src/document_model/`) and the TypeScript Frontend (`src/types/`).

## Contract Rules (Non-Negotiable)

1. **Wire Casing**: Every struct field and enum variant serializes in **`camelCase`** (`#[serde(rename_all = "camelCase")]`).
2. **Discriminated Unions**: Polymorphic AST nodes (`BlockNode`, `InlineNode`, `LineSpacing`) use internal tagging (`#[serde(tag = "type")]` or `#[serde(tag = "mode")]`) so TypeScript discriminated union narrowing (`node.type === "paragraph"`) matches Rust `serde_json` output byte-for-byte.
3. **Optionality**: Optional fields use `Option<T>` with `#[serde(skip_serializing_if = "Option::is_none")]` (and `#[serde(default)]` on deserialization) in Rust, corresponding to `field?: T` in TypeScript.
4. **Measurement Units**:
   - **Spatial Layout (`*Twips`)**: Integer **twips** (`1 inch = 1440 twips`, `1 pt = 20 twips`, `1 CSS px @ 96 DPI = 15 twips`).
   - **Font Size (`fontSizePt`)**: Floating-point **points** (`f32` / `number`, e.g., `11`, `12`, `14.5`). Rust converts to OOXML half-points via `(pt * 2.0).round() as u32`.
   - **Colors (`HexColor`)**: Uppercase 6-digit `#RRGGBB` string (e.g., `"#1E293B"`). Rust strips `#` when writing OOXML `w:val="1E293B"` and prepends `#` when reading (ignoring `"auto"` -> `None`).

---

## 1. TypeScript Interfaces (`src/types/ast.ts` & `src/types/ipc.ts`)

```typescript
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
  /** Base64 Data URI, e.g. "data:image/png;base64,..." */
  dataUri: string;
  /** Image MIME type, e.g. "image/png", "image/jpeg", "image/webp", "image/gif" */
  mimeType: string;
  /** Display width in twips (1 twip = 635 EMUs) */
  widthTwips?: number;
  /** Display height in twips (1 twip = 635 EMUs) */
  heightTwips?: number;
  /** Alternative text / description (<wp:docPr descr="..."/>) */
  alt?: string;
}

export interface HardBreakInline {
  type: "hardBreak"; // Maps to <w:br/>
}

export interface TabInline {
  type: "tab"; // Maps to <w:tab/>
}

// ============================================================================
// 1.8 Tauri v2 IPC Payloads & Errors (Target file: src/types/ipc.ts)
// ============================================================================

export interface DocumentSession {
  /** Absolute filesystem path, or null for unsaved "Untitled" documents */
  filePath: string | null;
  fileName: string;
  document: KaghazDocument;
}

export interface SaveDocumentRequest {
  /** Target path; if null, backend opens native Save As dialog */
  filePath: string | null;
  document: KaghazDocument;
}

export interface SaveDocumentResponse {
  saved: boolean; // false if user cancelled Save As dialog
  filePath: string | null;
  fileName: string | null;
}

export type AppErrorCode =
  | "IO_ERROR"
  | "INVALID_ZIP"
  | "MISSING_PART"
  | "MALFORMED_OOXML"
  | "UNSUPPORTED_SCHEMA"
  | "VALIDATION_ERROR"
  | "INTERNAL_ERROR";

export interface AppErrorPayload {
  code: AppErrorCode;
  message: string;
  details?: string;
}
```

---

## 2. Matching Rust `serde` Structs (`src-tauri/src/document_model/`)

Every struct and enum below is designed to serialize and deserialize **identically** to the TypeScript definitions above.

> **Important Note on `BlockNode` Serialization**: In Rust, `BlockNode` uses `#[serde(tag = "type", rename_all = "camelCase")]` with newtype variants (`BlockNode::Paragraph(ParagraphBlock)`). `serde` flattens `ParagraphBlock`'s fields alongside `"type": "paragraph"` automatically. Therefore, always serialize block items as `BlockNode` (never standalone `ParagraphBlock`) when crossing IPC boundaries.

```rust
// ============================================================================
// Kaghaz Canonical Document AST — Rust Serde Definitions
// Target module: src-tauri/src/document_model/
// ============================================================================

use serde::{Deserialize, Serialize};

pub const KAGHAZ_SCHEMA_VERSION: u32 = 1;

pub type HexColor = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextDirection {
    Ltr,
    Rtl,
    #[default]
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextAlignment {
    #[default]
    Start,
    Center,
    End,
    Left,
    Right,
    Justify,
}

// ----------------------------------------------------------------------------
// 2.1 Document Root & Metadata
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KaghazDocument {
    pub schema_version: u32,
    pub metadata: DocumentMetadata,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<String>,
}

// ----------------------------------------------------------------------------
// 2.2 Sections & Page Setup
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PageSizePreset {
    #[default]
    A4,
    Letter,
    Legal,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PageOrientation {
    #[default]
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMargins {
    pub top_twips: u32,
    pub right_twips: u32,
    pub bottom_twips: u32,
    pub left_twips: u32,
    pub header_twips: u32,
    pub footer_twips: u32,
}

impl Default for PageMargins {
    fn default() -> Self {
        Self {
            top_twips: 1440,
            right_twips: 1440,
            bottom_twips: 1440,
            left_twips: 1440,
            header_twips: 720,
            footer_twips: 720,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PageNumberFormat {
    #[default]
    Decimal,
    Persian,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSetup {
    pub preset: PageSizePreset,
    pub orientation: PageOrientation,
    pub width_twips: u32,
    pub height_twips: u32,
    pub margins: PageMargins,
    pub default_direction: TextDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_page_numbers: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_number_format: Option<PageNumberFormat>,
}

impl Default for PageSetup {
    fn default() -> Self {
        // Default: A4 Portrait (210mm x 297mm = 11906 x 16838 twips)
        Self {
            preset: PageSizePreset::A4,
            orientation: PageOrientation::Portrait,
            width_twips: 11906,
            height_twips: 16838,
            margins: PageMargins::default(),
            default_direction: TextDirection::Auto,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub page_setup: PageSetup,
    pub blocks: Vec<BlockNode>,
}

// ----------------------------------------------------------------------------
// 2.3 Block Nodes (Discriminated Union on `"type"`)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BlockNode {
    Paragraph(ParagraphBlock),
    Heading(HeadingBlock),
    List(ListBlock),
    Table(TableBlock),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum LineSpacing {
    #[serde(rename_all = "camelCase")]
    Multiple { factor: f32 },
    #[serde(rename_all = "camelCase")]
    Exact { twips: u32 },
    #[serde(rename_all = "camelCase")]
    AtLeast { twips: u32 },
}

impl Default for LineSpacing {
    fn default() -> Self {
        Self::Multiple { factor: 1.15 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphSpacing {
    pub before_twips: u32,
    pub after_twips: u32,
    pub line: LineSpacing,
}

impl Default for ParagraphSpacing {
    fn default() -> Self {
        Self {
            before_twips: 0,
            after_twips: 160,
            line: LineSpacing::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphIndent {
    pub start_twips: i32,
    pub end_twips: i32,
    pub first_line_twips: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphStyle {
    pub direction: TextDirection,
    pub alignment: TextAlignment,
    pub spacing: ParagraphSpacing,
    pub indent: ParagraphIndent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_next: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_lines: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_break_before: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphBlock {
    pub id: String,
    pub style: ParagraphStyle,
    pub inlines: Vec<InlineNode>,
}

// ----------------------------------------------------------------------------
// 2.4 Headings (1..=6)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadingBlock {
    pub id: String,
    /// Valid range: 1..=6 (validated on deserialization / AST check)
    pub level: u8,
    pub style: ParagraphStyle,
    pub inlines: Vec<InlineNode>,
}

// ----------------------------------------------------------------------------
// 2.5 Lists
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ListKind {
    Bullet,
    Ordered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ListNumberFormat {
    #[default]
    Decimal,
    Persian,
    LowerLetter,
    UpperLetter,
    LowerRoman,
    UpperRoman,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListItem {
    pub id: String,
    pub paragraph_style: ParagraphStyle,
    pub inlines: Vec<InlineNode>,
    pub children: Vec<ListBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListBlock {
    pub id: String,
    pub list_id: String,
    pub kind: ListKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_format: Option<ListNumberFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_index: Option<u32>,
    pub direction: TextDirection,
    pub items: Vec<ListItem>,
}

// ----------------------------------------------------------------------------
// 2.6 Tables
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum BorderStyle {
    None,
    #[default]
    Single,
    Double,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BorderSpec {
    pub style: BorderStyle,
    pub size_eighth_pt: u32,
    pub color: HexColor,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableBorders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside_horizontal: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside_vertical: Option<BorderSpec>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellBorders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<BorderSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellPadding {
    pub top_twips: u32,
    pub right_twips: u32,
    pub bottom_twips: u32,
    pub left_twips: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VerticalAlignment {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableProps {
    pub bidi_visual: bool,
    pub alignment: TextAlignment,
    pub column_widths_twips: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borders: Option<TableBorders>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableCell {
    pub id: String,
    pub is_header: bool,
    pub col_span: u32,
    pub row_span: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_twips: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_align: Option<VerticalAlignment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borders: Option<CellBorders>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding_twips: Option<CellPadding>,
    pub blocks: Vec<BlockNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRow {
    pub id: String,
    pub is_header: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_twips: Option<u32>,
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableBlock {
    pub id: String,
    pub props: TableProps,
    pub rows: Vec<TableRow>,
}

// ----------------------------------------------------------------------------
// 2.7 Inline Nodes, Hyperlinks & Text Runs
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum InlineNode {
    Text(TextRun),
    Hyperlink(HyperlinkInline),
    Image(ImageInline),
    HardBreak,
    Tab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum UnderlineStyle {
    #[default]
    None,
    Single,
    Double,
    Dotted,
    Wave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ScriptPosition {
    #[default]
    Normal,
    Superscript,
    Subscript,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRunStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<UnderlineStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strikethrough: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<ScriptPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cs_font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<TextDirection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRun {
    pub text: String,
    pub style: TextRunStyle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperlinkInline {
    pub href: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    pub runs: Vec<TextRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInline {
    pub data_uri: String,
    pub mime_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_twips: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_twips: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
}

// ----------------------------------------------------------------------------
// 2.8 Tauri IPC Payloads & Errors (src-tauri/src/commands/ & src-tauri/src/error/mod.rs)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSession {
    pub file_path: Option<String>,
    pub file_name: String,
    pub document: KaghazDocument,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentRequest {
    pub file_path: Option<String>,
    pub document: KaghazDocument,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentResponse {
    pub saved: bool,
    pub file_path: Option<String>,
    pub file_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppErrorCode {
    IoError,
    InvalidZip,
    MissingPart,
    MalformedOoxml,
    UnsupportedSchema,
    ValidationError,
    InternalError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppErrorPayload {
    pub code: AppErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}
```

---

## 3. OOXML (`word/document.xml`) <-> Canonical AST Mapping Matrix

| Canonical AST Field | OOXML Element / Attribute | Conversion Notes |
| :--- | :--- | :--- |
| `PageSetup.widthTwips`, `heightTwips` | `<w:pgSz w:w="..." w:h="..." w:orient="..."/>` | Direct integer twips (`11906 x 16838` for A4) |
| `PageSetup.margins.*Twips` | `<w:pgMar w:top="..." w:right="..." w:bottom="..." w:left="..." w:header="..." w:footer="..."/>` | Direct integer twips |
| `PageSetup.defaultDirection == "rtl"` | `<w:sectPr><w:bidi/></w:sectPr>` | Omitted when `"ltr"` or `"auto"` |
| `ParagraphStyle.direction == "rtl"` | `<w:pPr><w:bidi/></w:pPr>` | Explicit `"ltr"` emits `<w:bidi w:val="0"/>` |
| `ParagraphStyle.alignment` | `<w:pPr><w:jc w:val="start\|center\|end\|left\|right\|both"/></w:pPr>` | `"justify"` <-> `w:val="both"` |
| `ParagraphSpacing.beforeTwips`, `afterTwips` | `<w:spacing w:before="..." w:after="..."/>` | Direct integer twips |
| `LineSpacing::Multiple { factor }` | `<w:spacing w:line="..." w:lineRule="auto"/>` | `w:line = (factor * 240.0).round() as u32` |
| `HeadingBlock.level` (`1..=6`) | `<w:pStyle w:val="Heading1"/>` .. `"Heading6"` + `<w:outlineLvl w:val="0..5"/>` | Styled in `word/styles.xml` |
| `ListBlock` / `ListItem` | `<w:numPr><w:ilvl w:val="0..8"/><w:numId w:val="..."/></w:numPr>` | Backed by `word/numbering.xml` |
| `ListNumberFormat::Persian` | `<w:numFmt w:val="hindiNumbers"/>` (or `arabicAlpha`) | Renders `۱, ۲, ۳` (`list-style-type: persian` in CSS) |
| `TableProps.bidiVisual` | `<w:tblPr><w:bidiVisual/></w:tblPr>` | Reverses visual column order for RTL tables |
| `TableCell.colSpan` / `rowSpan` | `<w:gridSpan w:val="N"/>` / `<w:vMerge w:val="restart\|continue"/>` | Expanded/collapsed by parser/writer |
| `TextRunStyle.bold` | `<w:rPr><w:b/><w:bCs/></w:rPr>` | Both Latin & Complex Script flags emitted |
| `TextRunStyle.italic` | `<w:rPr><w:i/><w:iCs/></w:rPr>` | Both Latin & Complex Script flags emitted |
| `TextRunStyle.fontSizePt` | `<w:rPr><w:sz w:val="H"/><w:szCs w:val="H"/></w:rPr>` | `H = (fontSizePt * 2.0).round() as u32` |
| `TextRunStyle.fontFamily`, `csFontFamily` | `<w:rFonts w:ascii="F" w:hAnsi="F" w:cs="CS"/>` | `CS` defaults to `F` if `csFontFamily` is `None` |
| `TextRunStyle.color` | `<w:color w:val="RRGGBB"/>` | Strip `#` on write; prepend `#` on read |
| `InlineNode::Hyperlink` | `<w:hyperlink r:id="rIdX" w:tooltip="...">...</w:hyperlink>` | Target URI mapped in `word/_rels/document.xml.rels` |
| `InlineNode::HardBreak` / `Tab` | `<w:br/>` / `<w:tab/>` | Preserves soft line breaks and tabs |

---

## 4. Example Wire JSON Payload (Mixed Persian + English Document)

```json
{
  "schemaVersion": 1,
  "metadata": {
    "title": "گزارش معماری کاغذ",
    "author": "Ho3yn",
    "language": "fa-IR"
  },
  "sections": [
    {
      "id": "sec-1",
      "pageSetup": {
        "preset": "a4",
        "orientation": "portrait",
        "widthTwips": 11906,
        "heightTwips": 16838,
        "margins": {
          "topTwips": 1440,
          "rightTwips": 1440,
          "bottomTwips": 1440,
          "leftTwips": 1440,
          "headerTwips": 720,
          "footerTwips": 720
        },
        "defaultDirection": "rtl"
      },
      "blocks": [
        {
          "type": "heading",
          "id": "blk-1",
          "level": 1,
          "style": {
            "direction": "rtl",
            "alignment": "start",
            "spacing": {
              "beforeTwips": 240,
              "afterTwips": 120,
              "line": { "mode": "multiple", "factor": 1.2 }
            },
            "indent": { "startTwips": 0, "endTwips": 0, "firstLineTwips": 0 }
          },
          "inlines": [
            {
              "type": "text",
              "text": "معرفی واژه‌پرداز Kaghaz",
              "style": {
                "bold": true,
                "fontFamily": "Inter",
                "csFontFamily": "Vazirmatn",
                "fontSizePt": 18,
                "color": "#0F172A"
              }
            }
          ]
        },
        {
          "type": "paragraph",
          "id": "blk-2",
          "style": {
            "direction": "rtl",
            "alignment": "justify",
            "spacing": {
              "beforeTwips": 0,
              "afterTwips": 160,
              "line": { "mode": "multiple", "factor": 1.5 }
            },
            "indent": { "startTwips": 0, "endTwips": 0, "firstLineTwips": 0 }
          },
          "inlines": [
            {
              "type": "text",
              "text": "پشتیبانی بومی از متن دوزبانه با موتور ",
              "style": { "csFontFamily": "Vazirmatn", "fontSizePt": 12 }
            },
            {
              "type": "text",
              "text": "Rust + Tauri v2",
              "style": {
                "bold": true,
                "fontFamily": "Inter",
                "fontSizePt": 12,
                "direction": "ltr"
              }
            },
            {
              "type": "text",
              "text": " و سازگاری کامل با استاندارد ",
              "style": { "csFontFamily": "Vazirmatn", "fontSizePt": 12 }
            },
            {
              "type": "hyperlink",
              "href": "https://ecma-international.org/publications-and-standards/standards/ecma-376/",
              "tooltip": "ECMA-376 Office Open XML",
              "runs": [
                {
                  "text": "OOXML",
                  "style": {
                    "underline": "single",
                    "color": "#2563EB",
                    "fontFamily": "Inter",
                    "fontSizePt": 12,
                    "direction": "ltr"
                  }
                }
              ]
            },
            {
              "type": "text",
              "text": ".",
              "style": { "csFontFamily": "Vazirmatn", "fontSizePt": 12 }
            }
          ]
        }
      ]
    }
  ]
}
```
