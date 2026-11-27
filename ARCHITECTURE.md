# Kaghaz — System Architecture (`ARCHITECTURE.md`)

**Kaghaz** (کاغذ — *"Paper"*) is a fast, lightweight, offline-first desktop word processor built on **Tauri v2**, **Rust (2024 edition)**, and **React 19 + TypeScript + Tailwind CSS v4 + TipTap (ProseMirror)**. It is engineered from the ground up for crisp paginated **A4 / US Letter** layout, high-fidelity `.docx` (ECMA-376 Office Open XML) reading and writing, and native **bidirectional (RTL/LTR)** authoring for mixed Persian/Arabic and English documents.

---

## 1. Architectural Principles

1. **Strict Process Boundary & Zero OOXML in the Frontend**
   - **Rust Core (`src-tauri`)** owns all filesystem I/O, ZIP archive streaming (`zip`), streaming XML parsing/serialization (`quick-xml`), style/numbering resolution, and Canonical AST validation.
   - **React Frontend (`src`)** never touches raw XML or `.docx` bytes. It consumes and emits only the strictly typed **Canonical Document AST** over Tauri v2 IPC.
2. **Canonical AST as the Single Contract**
   - Rust and TypeScript communicate exclusively through a versioned JSON AST (`schemaVersion: 1`) defined in [`SCHEMA_CONTRACT.md`](./SCHEMA_CONTRACT.md).
   - TipTap's internal ProseMirror document tree is **not** coupled to Rust; a dedicated pure-TypeScript adapter layer (`src/bridge/`) translates between the Canonical AST and ProseMirror JSON.
3. **Integer Twips for Layout Geometry (Zero Round-Trip Drift)**
   - All spatial layout measurements (page width/height, margins, paragraph spacing, indents, table column widths, borders) are stored in **twips** (`1/20 pt`, `1440 twips = 1 inch`).
   - At standard web `96 DPI`, **`1 CSS px = 15 twips` exactly** (`1440 / 96 = 15`), giving deterministic pixel rendering on screen with zero floating-point drift when round-tripping `.docx -> AST -> .docx`.
4. **First-Class Bidirectional (RTL/LTR) & Complex Script Fidelity**
   - Directionality (`ltr | rtl | auto`) is modeled explicitly at the **Section**, **Paragraph/Heading**, **List**, **Table (`bidiVisual`)**, and **Inline Run** levels.
   - The OOXML writer emits both Latin (`w:rFonts w:ascii/hAnsi`, `w:sz`, `w:b`, `w:i`) and Complex Script (`w:rFonts w:cs`, `w:szCs`, `w:bCs`, `w:iCs`, `w:bidi`, `w:rtl`) properties so Microsoft Word, LibreOffice, and Kaghaz render Persian/Arabic mixed with English identically.

---

## 2. High-Level System Data Flow

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                              DISK (.docx OOXML)                              │
│  [Content_Types].xml | _rels/.rels | word/document.xml | styles | numbering  │
└───────────────────┬──────────────────────────────────────▲───────────────────┘
                    │ zip + quick-xml (read)               │ quick-xml + zip (write)
┌───────────────────▼──────────────────────────────────────┴───────────────────┐
│                          RUST CORE (src-tauri/src/)                          │
│                                                                              │
│  ┌───────────────┐      ┌────────────────────┐      ┌───────────────┐        │
│  │  docx_parser  │─────▶│   document_model   │─────▶│  docx_writer  │        │
│  └───────────────┘      │ (Canonical AST rs) │      └───────────────┘        │
│                         └─────────┬──────────┘                               │
│                                   │ serde_json                               │
│                         ┌─────────▼──────────┐      ┌───────────────┐        │
│                         │      commands      │◀────▶│     error     │        │
│                         │  (Tauri v2 IPC)    │      └───────────────┘        │
│                         └─────────┬──────────┘                               │
└───────────────────────────────────┼──────────────────────────────────────────┘
                                    │ Tauri invoke() IPC (JSON AST)
┌───────────────────────────────────▼──────────────────────────────────────────┐
│                         REACT FRONTEND (src/)                                │
│                                                                              │
│  ┌────────────────────────────────────────────────────────────────────────┐  │
│  │               bridge/ (astToTipTap.ts  ◀──▶  tipTapToAst.ts)           │  │
│  └────────────────────────────────┬───────────────────────────────────────┘  │
│                                   │                                          │
│  ┌──────────────────────┐  ┌──────▼───────────────────┐  ┌────────────────┐  │
│  │   Ribbon / Toolbar   │─▶│ TipTap / ProseMirror     │◀─│ Page Layout &  │  │
│  │ (Formatting + BiDi)  │  │ Custom BiDi Extensions   │  │ A4/Letter CSS  │  │
│  └──────────────────────┘  └──────────────────────────┘  └────────────────┘  │
└──────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Rust Core Architecture (`src-tauri/`)

Note: Per Tauri v2 conventions in `src-tauri/Cargo.toml`, the library crate is named `kaghaz_lib` (`src-tauri/src/lib.rs`) and `src-tauri/src/main.rs` is a thin binary entrypoint calling `kaghaz_lib::run()`. Enabling unit and integration tests via `cargo test` runs directly against `kaghaz_lib`.

### 3.1 Directory Structure

```text
src-tauri/
├── Cargo.toml
├── tauri.conf.json
├── capabilities/
│   └── default.json              # Tauri v2 permissions (core, dialog, opener)
├── src/
│   ├── main.rs                   # Thin desktop binary entrypoint
│   ├── lib.rs                    # Tauri Builder, plugin init, state & command registration
│   │
│   ├── error/
│   │   └── mod.rs                # AppError, AppErrorCode, AppErrorPayload (thiserror + serde)
│   │
│   ├── document_model/
│   │   ├── mod.rs                # Re-exports Canonical AST types & defaults
│   │   ├── units.rs              # Twips <-> pt <-> half-points conversion helpers
│   │   ├── document.rs           # KaghazDocument (schemaVersion: 1), DocumentMetadata
│   │   ├── section.rs            # Section, PageSetup, PageMargins, PageSizePreset
│   │   ├── block.rs              # BlockNode, ParagraphBlock, HeadingBlock, ListBlock
│   │   ├── inline.rs             # InlineNode, TextRun, HyperlinkInline, TextRunStyle
│   │   ├── table.rs              # TableBlock, TableProps, TableRow, TableCell, Borders
│   │   └── validate.rs           # validate_document(&KaghazDocument) -> Result<(), AppError>
│   │
│   ├── docx_parser/
│   │   ├── mod.rs                # Public parse_docx_bytes(&[u8]) / parse_docx_path(&Path) API
│   │   ├── package.rs            # ZIP container validation & XML part extraction (`zip` crate)
│   │   ├── metadata.rs           # Parses docProps/core.xml (title, author, timestamps)
│   │   ├── styles.rs             # Parses word/styles.xml (Normal, Heading1..6, defaults, rFonts)
│   │   ├── numbering.rs          # Parses word/numbering.xml (abstractNum, numId -> ListNumberFormat)
│   │   ├── relationships.rs      # Parses word/_rels/document.xml.rels (r:id -> hyperlink URI)
│   │   ├── list_grouper.rs       # Reconstructs hierarchical ListBlock trees from flat w:numPr
│   │   └── document_xml.rs       # Streaming quick-xml state machine -> Sections & BlockNodes
│   │
│   ├── docx_writer/
│   │   ├── mod.rs                # Public write_docx_bytes(&KaghazDocument) / write_docx_path API
│   │   ├── package.rs            # Atomic temp-file ZIP writer & OOXML archive assembly
│   │   ├── content_types.rs      # Emits [Content_Types].xml
│   │   ├── relationships.rs      # Emits _rels/.rels & word/_rels/document.xml.rels (hyperlinks)
│   │   ├── metadata_xml.rs       # Emits docProps/core.xml & docProps/app.xml
│   │   ├── styles_xml.rs         # Emits clean word/styles.xml with Latin + CS font defaults
│   │   ├── numbering_xml.rs      # Emits word/numbering.xml (bullet, decimal, persian, roman, etc.)
│   │   └── document_xml.rs       # Serializes BlockNodes, w:sectPr, w:bidi, w:rPr (Latin + CS)
│   │
│   └── commands/
│       ├── mod.rs                # Tauri command exports
│       ├── document_cmds.rs      # #[tauri::command] new_document, open_docx, save_docx
│       └── state.rs              # SessionState (active path, session tracking)
│
└── tests/
    ├── common/
    │   └── mod.rs                # Deterministic programmatic .docx ZIP fixture builder
    ├── fixtures_smoke_test.rs    # Fixture archive & XML sanity checks
    ├── parser_tests.rs           # docx_parser unit/integration tests
    ├── writer_tests.rs           # docx_writer & BiDi/CS tag assertions
    └── roundtrip_tests.rs        # AST -> .docx -> AST & BiDi/ZWNJ torture tests
```

### 3.2 Module Responsibilities

#### `error` (`src-tauri/src/error/mod.rs`)
- Defines `AppError` using `thiserror::Error` and `AppErrorCode` (`IO_ERROR`, `INVALID_ZIP`, `MISSING_PART`, `MALFORMED_OOXML`, `UNSUPPORTED_SCHEMA`, `VALIDATION_ERROR`, `INTERNAL_ERROR`).
- Implements `serde::Serialize` for `AppError` (serializing into `AppErrorPayload { code, message, details }`) as required by Tauri v2 `Result<T, AppError>` command return signatures.

#### `document_model` (`src-tauri/src/document_model/`)
- Pure data structures (`schema_version: u32 = 1`) with zero XML or Tauri dependencies.
- Provides constructors for default **A4 (`11906 x 16838` twips)** and **US Letter (`12240 x 15840` twips)** documents, UUID node ID generation, unit helpers, and `validate_document(&KaghazDocument) -> Result<(), AppError>` checks (enforcing `schema_version == 1`, non-empty sections, `HeadingBlock.level` in `1..=6`, valid `#RRGGBB` hex colors, and non-empty `TableCell.blocks`).

#### `docx_parser` (`src-tauri/src/docx_parser/`)
- Uses `zip::ZipArchive` over buffered readers/slices (preventing zip-bomb OOM by capping uncompressed part sizes to 64 MB and max entries to 2,048 in Phase 1).
- Parses parts in resolution order:
  1. `docProps/core.xml` -> `DocumentMetadata` (optional; gracefully defaults if absent).
  2. `word/styles.xml` -> style inheritance map (`basedOn`, `Normal` defaults, `Heading1`–`Heading6` detection via `w:outlineLvl` or canonical style IDs).
  3. `word/numbering.xml` -> maps `(numId, ilvl)` to `(ListKind, ListNumberFormat, startIndex)`, including `ListNumberFormat::Persian` (`hindiNumbers` / Persian numerals).
  4. `word/_rels/document.xml.rels` -> maps `r:id` relationship IDs to external/internal hyperlink target URIs.
  5. `word/document.xml` -> streaming `quick_xml::Reader` state machine:
     - Resolves effective run and paragraph properties by merging style defaults with direct formatting (`w:pPr`, `w:rPr`), and parses `<w:hyperlink>` into `InlineNode::Hyperlink`.
     - Preserves `U+200C` (Zero-Width Non-Joiner) and `xml:space="preserve"` text verbatim.
     - Reconstructs hierarchical `ListBlock` trees from flat `<w:p>` elements bearing `<w:numPr>` using an active `(numId, ilvl)` stack.
     - Reconstructs `TableBlock` row/col spans (`w:gridSpan` -> `colSpan`, `w:vMerge="restart"|"continue"` -> `rowSpan`) and RTL visual column order (`w:bidiVisual`).
     - Extracts `<w:sectPr>` (both paragraph-nested section breaks and body-trailing `<w:sectPr>`) into `Section` definitions.

#### `docx_writer` (`src-tauri/src/docx_writer/`)
- Deterministic, streaming XML emission via `quick_xml::Writer` into a `zip::ZipWriter` buffer, written atomically to disk via sibling temp-file rename (`.kaghaz-tmp-<uuid>.docx` -> target `.docx`) so crashes never corrupt an existing user file.
- **OOXML BiDi & Complex Script Guarantees**:
  - Paragraphs with `direction == Rtl` (or `Auto` whose first-strong character is RTL) emit `<w:bidi/>`; explicit `Ltr` emits `<w:bidi w:val="0"/>`.
  - Runs always synchronize Complex Script tags alongside Latin tags:
    - `bold: true` -> `<w:b/><w:bCs/>`
    - `italic: true` -> `<w:i/><w:iCs/>`
    - `fontSizePt: 12.0` -> `<w:sz w:val="24"/><w:szCs w:val="24"/>`
    - `fontFamily` / `csFontFamily` -> `<w:rFonts w:ascii="..." w:hAnsi="..." w:cs="..."/>`
    - `direction: Some(Rtl)` -> `<w:rtl/>`
  - Hyperlinks emit `<w:hyperlink r:id="rIdX">` paired with `External` relationships in `word/_rels/document.xml.rels`.
  - Text nodes with leading/trailing/repeated spaces emit `xml:space="preserve"` on `<w:t>`, keeping `U+200C` (ZWNJ) intact in UTF-8 output.
  - Tables always emit `<w:tblGrid>` and ensure every `<w:tc>` ends with a `<w:p>` per ECMA-376 §17.4.66.

#### `commands` (`src-tauri/src/commands/`)
Exposes thin, async Tauri IPC commands (offloading blocking ZIP/disk work via `tokio::task::spawn_blocking`):
- `new_document(preset?: PageSizePreset, default_direction?: TextDirection) -> Result<DocumentSession, AppError>`
- `open_docx(path?: String) -> Result<Option<DocumentSession>, AppError>` *(opens native file picker via `tauri-plugin-dialog` if `path` is `None`; returns `Ok(None)` if user cancels dialog)*
- `save_docx(request: SaveDocumentRequest) -> Result<SaveDocumentResponse, AppError>` *(validates AST, writes to `request.file_path` or prompts Save As dialog if `None`)*

---

## 4. React Frontend Architecture (`src/`)

### 4.1 Directory Structure

```text
src/
├── main.tsx                        # React 19 root mount
├── App.tsx                         # Top-level application shell & keyboard shortcut listener
├── styles/
│   ├── globals.css                 # Tailwind CSS v4 @import + base desktop chrome styles
│   ├── fonts.css                   # @font-face stacks (Vazirmatn + Inter)
│   └── sheet.css                   # Paginated A4/Letter sheet geometry, @media print, BiDi rules
│
├── types/
│   ├── ast.ts                      # Exact TypeScript Canonical AST interfaces (matches SCHEMA_CONTRACT.md)
│   ├── ipc.ts                      # DocumentSession, SaveDocumentRequest, SaveDocumentResponse, AppErrorPayload
│   └── ui.ts                       # Ribbon tab, zoom, and UI state types
│
├── services/
│   └── tauriClient.ts              # Strongly typed wrappers around invoke("new_document" | "open_docx" | "save_docx")
│
├── bridge/
│   ├── astToTipTap.ts              # Pure transformer: KaghazDocument -> TipTap JSONContent
│   ├── tipTapToAst.ts              # Pure transformer: TipTap JSONContent + base KaghazDocument -> KaghazDocument
│   └── units.ts                    # Twips <-> CSS px (1px = 15 twips), mm, pt <-> half-points helpers
│
├── editor/
│   ├── PageCanvas.tsx              # Paginated A4/Letter paper sheet container & visual page-break guides
│   ├── KaghazEditor.tsx            # TipTap editor host & transaction wiring
│   ├── bidi/
│   │   ├── detectDirection.ts      # Unicode UAX #9 first-strong character RTL/LTR detector
│   │   └── persianInput.ts         # Shift+Space -> U+200C (ZWNJ) input plugin
│   └── extensions/
│       ├── index.ts                # Assembled TipTap extension kit
│       ├── TextDirection.ts        # Adds dir ("ltr" | "rtl" | "auto") & Mod-Shift-Left/Right shortcuts
│       ├── ParagraphLayout.ts      # Paragraph/Heading alignment, spacing, and indent attributes
│       ├── TypographyMarks.ts      # fontFamily, csFontFamily, fontSizePt, color, backgroundColor, underline, script, direction
│       ├── ListConfig.ts           # BulletList/OrderedList with dir, listId, numberFormat ("persian", etc.), startIndex
│       └── TableConfig.ts          # Table/Row/Cell with bidiVisual, columnWidthsTwips, borders, backgroundColor
│
├── store/
│   └── documentStore.ts            # Lightweight Zustand store: session metadata, PageSetup, zoomPercent, isDirty
│
└── components/
    ├── TitleBar/
    │   └── DocumentHeader.tsx      # Filename, dirty indicator, New / Open / Save / Save As, Undo / Redo
    ├── Ribbon/
    │   ├── RibbonToolbar.tsx       # Compact modern Ribbon (Home, Insert, Layout tabs)
    │   ├── TypographyGroup.tsx     # Font family (Persian + Latin presets), fontSizePt, B/I/U/S, colors
    │   ├── ParagraphGroup.tsx      # RTL (¶←) / LTR (→¶) / Auto toggles, alignment, line spacing, lists
    │   ├── InsertGroup.tsx         # Table N×M picker, row/col controls, page break, hyperlink dialog
    │   └── PageLayoutGroup.tsx     # A4 vs Letter, Portrait vs Landscape, margins, defaultDirection
    └── StatusBar/
        └── StatusBar.tsx           # Word/char count, active RTL/LTR badge, paper preset, zoom slider (50%–200%)
```

### 4.2 Paginated A4 / Letter Rendering Strategy
- **Exact Physical Proportions at 96 DPI (`1 px = 15 twips`)**:
  - **A4 Portrait**: `11906 × 16838 twips` -> `793.73px × 1122.53px` (default margins `1440 twips` = `96px` on all sides).
  - **US Letter Portrait**: `12240 × 15840 twips` -> `816px × 1056px` (default margins `1440 twips` = `96px`).
- **Visual Pagination in Phase 1**:
  - `PageCanvas.tsx` and `sheet.css` apply CSS custom properties (`--page-width`, `--page-min-height`, `--margin-top`, `--margin-right`, `--margin-bottom`, `--margin-left`) derived directly from `Section.pageSetup`.
  - Visual page-break guide lines render at exact printable content height intervals `contentHeightPx = (heightTwips - marginTopTwips - marginBottomTwips) / 15`, keeping continuous ProseMirror selection, undo/redo, and cross-page cursor movement 100% native.
  - `@media print` strips the workspace desk background, toolbar, and status bar, emitting native `@page { size: A4; margin: ... }` sheets.

### 4.3 Native Bidirectional (RTL/LTR) Editor Design
Mixed Persian/Arabic + English authoring is treated as a core invariant, not an afterthought:
1. **Block-Level Direction (`dir="rtl" | "ltr" | "auto"`)**:
   - Every paragraph, heading, list, and table cell supports an explicit `dir` attribute in the DOM via `TextDirection.ts`.
   - When `dir="auto"` (default for new untitled blocks if not overridden by `PageSetup.defaultDirection`), `detectDirection.ts` evaluates the **Unicode UAX #9 First-Strong heuristic** (scanning past neutral punctuation/digits to find the first `L` vs `R`/`AL` codepoint in `U+0600..U+06FF`, `U+0750..U+077F`, `U+08A0..U+08FF`, `U+FB50..U+FDFF`, `U+FE70..U+FEFF`) and resolves visual alignment seamlessly.
2. **Keyboard Shortcuts, ZWNJ & Toolbar Parity**:
   - `Ctrl+Shift+Right` (`Cmd+Shift+Right` on macOS): sets selected block(s) to `direction: "rtl"`, `alignment: "start"`.
   - `Ctrl+Shift+Left` (`Cmd+Shift+Left` on macOS): sets selected block(s) to `direction: "ltr"`, `alignment: "start"`.
   - `Shift+Space`: inserts `U+200C` (Zero-Width Non-Joiner / نیم‌فاصله) via `persianInput.ts` cleanly inside undo history.
3. **Dual-Script Font Stack & Persian Lists**:
   - Kaghaz configures a metric-harmonized CSS font stack where Latin glyphs render in `Inter` (or user-selected `fontFamily`) and Arabic/Persian codepoints automatically fall back to `Vazirmatn` (or user-selected `csFontFamily`), eliminating jagged baseline mismatches in mixed sentences like:
     > «این فایل در نرم‌افزار Kaghaz v0.1 با فرمت OOXML ذخیره شد.»
   - Ordered lists support `numberFormat: "persian"` (`list-style-type: persian` -> `۱, ۲, ۳`).
4. **Logical CSS Layout**:
   - Lists and block indents use CSS logical properties (`padding-inline-start`, `margin-inline-start`, `margin-inline-end`) so bullets, ordered numbers, and indents automatically mirror in RTL paragraphs.
   - Tables with `bidiVisual: true` set `dir="rtl"` on `<table>`, placing Column 0 on the right edge matching Microsoft Word.

---

## 5. Intermediate Document Representation (Canonical JSON AST)

The **Canonical AST** is the boundary representation between Rust and TypeScript. Full type definitions are specified in [`SCHEMA_CONTRACT.md`](./SCHEMA_CONTRACT.md).

### 5.1 Design Decisions
- **Tree Hierarchy**:
  `KaghazDocument` (`schemaVersion: 1`) -> `metadata` + `sections: Section[]` -> `pageSetup` + `blocks: BlockNode[]`.
- **Discriminated Unions (`"type"` tag)**:
  - `BlockNode` is discriminated by `"type"`: `"paragraph" | "heading" | "list" | "table"`.
  - `InlineNode` is discriminated by `"type"`: `"text" | "hyperlink" | "hardBreak" | "tab"`.
  - Both Rust (`#[serde(tag = "type", rename_all = "camelCase")]`) and TypeScript (`block.type`) narrow exhaustively at compile time.
- **Stable Node IDs**:
  Every `Section`, `BlockNode`, `ListItem`, `TableRow`, and `TableCell` carries an `id: string` so React keys, pagination anchors, and future collaborative/comment extensions remain stable across edits.
- **Normalized List Hierarchy**:
  OOXML stores lists as flat paragraphs with `(numId, ilvl)`. ProseMirror stores lists as nested trees. Our Canonical AST normalizes lists into hierarchical `ListBlock -> ListItem -> children: ListBlock[]`, isolating all flat-`<w:numPr>` stack reconstruction inside Rust (`docx_parser` / `docx_writer`) and keeping the TipTap bridge trivial and bug-free.
- **State Synchronization Performance**:
  - TipTap does **not** invoke Rust on every keystroke. Editing happens at 60–120fps purely inside ProseMirror in memory.
  - Only `isDirty: true` is toggled in `documentStore` on editor transactions.
  - `tipTapToAst()` runs only when saving (`Ctrl+S` / Save button / Auto-save debounce), serializing a typical 50-page document in `< 3 ms` in JS and `< 8 ms` in Rust (`quick-xml` + `zip`).

---

## 6. Technology Stack & Key Crate / Package Choices

| Layer | Package / Crate | Purpose |
| :--- | :--- | :--- |
| **Desktop Runtime** | `tauri` v2, `tauri-plugin-dialog` v2, `tauri-plugin-opener` v2 | Lightweight OS webview window, native Open/Save `.docx` dialogs, IPC |
| **OOXML Archive** | `zip` (v2, `deflate` feature) | Fast, safe reading/writing of `.docx` ZIP packages |
| **OOXML XML** | `quick-xml` (v0.37+) | Zero-copy / low-allocation pull parser & streaming XML writer |
| **Error & IDs** | `thiserror` (v2), `uuid` (v1, `v4` feature) | Structured Rust errors (`AppError`) and unique AST node IDs |
| **Serialization** | `serde` (v1), `serde_json` (v1) | Strict camelCase JSON serialization matching TS interfaces |
| **UI & Styling** | `react` 19, `tailwindcss` v4 (`@tailwindcss/vite`), `lucide-react` | Crisp desktop Ribbon UI, A4/Letter canvas, icons |
| **Editor Engine** | `@tiptap/react`, `@tiptap/starter-kit`, `@tiptap/extension-link`, `@tiptap/extension-table*`, `@tiptap/extension-underline`, `@tiptap/extension-text-style` | Extensible ProseMirror foundation |
| **Frontend State** | `zustand` (v5) | Minimal reactive store for session state, page setup, and zoom |
| **Testing** | `cargo test`, `pretty_assertions`, `tempfile`, `vitest` | Rust round-trip `.docx` tests & TS AST<->TipTap bridge unit tests |
