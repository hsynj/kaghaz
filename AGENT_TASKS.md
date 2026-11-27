# Kaghaz — Phase 1 Agent Task Breakdown (MVP Editor + `.docx` Reader/Writer)

> **Objective:** Deliver a fast, strictly typed MVP desktop Word Processor supporting native `.docx` open/save round-tripping, A4/Letter paginated sheet layout, Ribbon formatting controls, headings, lists, tables, and first-class Persian/Arabic + English (RTL/LTR) bidirectional editing.  
> **Reference Contracts:** [`ARCHITECTURE.md`](./ARCHITECTURE.md) · [`SCHEMA_CONTRACT.md`](./SCHEMA_CONTRACT.md)

---

## 1. Team Roles & Ownership Guardrails

To enable conflict-free parallel execution, every file in the repository has a single primary owner per wave:

| Agent | Role | Primary Ownership Boundaries |
| :--- | :--- | :--- |
| **Hydrogen** | Scaffolding, Dependencies, `.docx` Fixtures & QA Suite | `Cargo.toml`, `package.json`, `vite.config.ts`, `src-tauri/capabilities/*`, module skeleton stubs, `src-tauri/tests/**`, `src/**/__tests__/*` |
| **Carbon** | Core Rust Engine (`.docx` Parser/Writer, AST Model, Tauri IPC) | `src-tauri/src/error/mod.rs`, `src-tauri/src/document_model/**`, `src-tauri/src/docx_parser/**`, `src-tauri/src/docx_writer/**`, `src-tauri/src/commands/**`, `src-tauri/src/lib.rs`, `src/services/tauriClient.ts` |
| **Neon** | React + Tailwind UI, Paginated Sheet, TipTap & BiDi Extensions | `src/types/**`, `src/store/**`, `src/bridge/**`, `src/editor/**`, `src/components/**`, `src/styles/**`, `src/App.tsx` |

---

## 2. Execution Dependency Graph (Waves 0–3)

```mermaid
flowchart TD
    H01["H-01: Workspace Dependencies,\nTailwind v4 & Module Skeletons"]
    H02["H-02: Deterministic .docx\nTest Fixture Generator"]

    C01["C-01: Rust Error & Canonical\ndocument_model + Validator"]
    N01["N-01: TS Schema Types, Zustand Store\n& Paginated A4/Letter PageCanvas"]

    C02["C-02: docx_parser\n(ZIP + quick-xml + BiDi + List Grouping)"]
    C03["C-03: docx_writer\n(ECMA-376 OOXML + w:bidi/w:szCs + Atomic Zip)"]
    N02["N-02: TipTap Core & First-Class\nRTL/LTR BiDi Extensions"]
    N03["N-03: AST <-> TipTap Bridge,\nRibbon Toolbar & Status Bar"]

    C04["C-04: Tauri v2 IPC Commands,\nFile Dialogs & End-to-End Wiring"]
    H03["H-03: Round-Trip Integration Suite,\nBiDi/ZWNJ Torture Tests & Release Gate"]

    H01 --> H02
    H01 --> C01
    H01 --> N01

    C01 --> C02
    C01 --> C03
    H02 --> C02

    N01 --> N02
    N02 --> N03

    C02 --> C04
    C03 --> C04
    N03 --> C04

    C04 --> H03
```

---

## 3. Atomic Tasks

---

### Wave 0 — Foundation & Test Fixtures (Sequential Bootstrap)

#### `H-01` — Workspace Dependencies, Capabilities & Module Scaffolding
- **Assigned Agent:** **Hydrogen**
- **Dependencies:** None
- **Owned Files:**
  - `src-tauri/Cargo.toml`, `src-tauri/capabilities/default.json`, `src-tauri/tauri.conf.json`
  - `package.json`, `vite.config.ts`
  - Empty compiling module stubs: `src-tauri/src/{error/mod.rs,document_model/mod.rs,docx_parser/mod.rs,docx_writer/mod.rs,commands/mod.rs}`
- **Scope:**
  1. Add Rust dependencies to `src-tauri/Cargo.toml`:
     - `quick-xml = { version = "0.37", features = ["serialize"] }`
     - `zip = { version = "2", default-features = false, features = ["deflate"] }`
     - `thiserror = "2"`
     - `uuid = { version = "1", features = ["v4", "serde"] }`
     - `tauri-plugin-dialog = "2"`
  2. Add frontend dependencies to `package.json`:
     - `@tiptap/react`, `@tiptap/pm`, `@tiptap/starter-kit`, `@tiptap/extension-underline`, `@tiptap/extension-text-style`, `@tiptap/extension-color`, `@tiptap/extension-highlight`, `@tiptap/extension-link`, `@tiptap/extension-table`, `@tiptap/extension-table-row`, `@tiptap/extension-table-cell`, `@tiptap/extension-table-header`
     - `@tauri-apps/plugin-dialog`, `zustand`, `lucide-react`
     - Dev dependencies: `tailwindcss`, `@tailwindcss/vite`, `vitest`, `@testing-library/react`, `jsdom`
  3. Configure `@tailwindcss/vite` in `vite.config.ts`, add `"test": "vitest run"` script to `package.json`, update window defaults in `tauri.conf.json` (`1280×860`, title `"Kaghaz"`), and register `dialog:default` in `src-tauri/capabilities/default.json` and `lib.rs`.
  4. Create compiling stub files for the 5 Rust top-level modules (`error`, `document_model`, `docx_parser`, `docx_writer`, `commands`) declared in `src-tauri/src/lib.rs`.
- **Acceptance Criteria:**
  - [ ] All Cargo crates and npm packages resolve cleanly with lockfiles updated.
  - [ ] `src-tauri/src/lib.rs` declares `pub mod commands; pub mod document_model; pub mod docx_parser; pub mod docx_writer; pub mod error;`.
  - [ ] Both Rust and TypeScript builds succeed with zero warnings.
- **Verification Commands:**
  ```bash
  cd src-tauri && cargo check --all-targets
  npm run build
  npm test -- --passWithNoTests
  ```

---

#### `H-02` — Deterministic `.docx` Test Fixture Suite & Builder
- **Assigned Agent:** **Hydrogen**
- **Dependencies:** `H-01`
- **Owned Files:**
  - `src-tauri/tests/common/mod.rs`
  - `src-tauri/tests/fixtures_smoke_test.rs`
- **Scope:**
  1. Build a lightweight programmatic `.docx` ZIP fixture assembler in `src-tauri/tests/common/mod.rs` (packing raw valid ECMA-376 XML templates with `zip::ZipWriter` in memory or `tempdir`) so tests never rely on opaque binary blobs alone.
  2. Provide 5 canonical fixture generators:
     - `fixture_minimal_ltr()`: Single A4 section, English title + body paragraph.
     - `fixture_persian_bidi_mixed()`: RTL paragraphs (`<w:bidi/>`), Persian text containing `U+200C` (نیم‌فاصله, e.g. `"می‌روم"`), embedded LTR English technical terms, and `<w:rFonts w:cs="Vazirmatn"/>` + `<w:szCs w:val="28"/>`.
     - `fixture_rich_formatting_headings()`: `Heading1`–`Heading3`, bold/italic/underline/strike, hex colors, custom spacing/indents, and an external hyperlink.
     - `fixture_lists_and_tables()`: Nested bullet + Persian-numbered lists (`numbering.xml`) and a 3×3 RTL table (`<w:bidiVisual/>`, `gridCol`, merged cell `gridSpan`, cell background shading).
     - `fixture_corrupted_archives()`: Truncated non-ZIP bytes, ZIP missing `word/document.xml`, and malformed unclosed XML tags.
- **Acceptance Criteria:**
  - [ ] All 4 valid fixtures produce spec-valid ZIP archives containing `[Content_Types].xml`, `_rels/.rels`, and `word/document.xml`.
  - [ ] Smoke tests verify ZIP entry readability and XML well-formedness via `quick-xml`.
- **Verification Commands:**
  ```bash
  cd src-tauri && cargo test --test fixtures_smoke_test
  ```

---

### Wave 1 — Canonical AST Models & Paginated Sheet Shell (Parallel)

#### `C-01` — Rust Error Types, Canonical `document_model` & AST Validator
- **Assigned Agent:** **Carbon**
- **Dependencies:** `H-01`
- **Owned Files:**
  - `src-tauri/src/error/mod.rs`
  - `src-tauri/src/document_model/{mod.rs,units.rs,document.rs,section.rs,block.rs,inline.rs,table.rs,validate.rs}`
- **Scope:**
  1. Implement `AppError`, `AppErrorCode`, and `AppErrorPayload` in `src-tauri/src/error/mod.rs` with custom `serde::Serialize` outputting `{ code, message, details }` exactly per `SCHEMA_CONTRACT.md` §1.8 & §2.8.
  2. Implement every struct, enum, default constructor (`KaghazDocument::new_blank(preset, default_direction)`), and unit conversion helper (`twips_to_pt`, `pt_to_twips`, `half_points_to_pt`, `pt_to_half_points`) in `document_model/` (including `ListNumberFormat::Persian` and `InlineNode::Hyperlink(HyperlinkInline)`).
  3. Implement `document_model::validate::validate_document(&KaghazDocument) -> Result<(), AppError>`:
     - Enforces `schema_version == 1` (`KAGHAZ_SCHEMA_VERSION`), non-empty `sections`, positive page dimensions (`width_twips > margins.left_twips + margins.right_twips`), heading levels in `1..=6`, valid `#RRGGBB` hex colors, and non-empty `TableCell.blocks`.
  4. Include inline `#[cfg(test)]` serde JSON snapshot tests verifying exact `camelCase` keys and discriminated union tags against the JSON example in `SCHEMA_CONTRACT.md` §4.
- **Acceptance Criteria:**
  - [ ] Deserializing the exact JSON payload from `SCHEMA_CONTRACT.md` §4 into `KaghazDocument` and re-serializing produces identical JSON AST values.
  - [ ] Invalid `schema_version` (`!= 1`), invalid heading levels (`0`, `7`), malformed hex strings (`"red"`, `"#12345"`), and zero-section documents return `AppError` with `AppErrorCode::ValidationError` (or `UnsupportedSchema`).
  - [ ] Zero `tauri`, `zip`, or `quick-xml` imports exist inside `document_model`.
- **Verification Commands:**
  ```bash
  cd src-tauri && cargo test document_model::
  ```

---

#### `N-01` — TypeScript AST Contract, Document Store & Paginated A4/Letter Shell
- **Assigned Agent:** **Neon**
- **Dependencies:** `H-01`
- **Owned Files:**
  - `src/types/{ast.ts,ipc.ts,ui.ts}`
  - `src/bridge/units.ts`
  - `src/store/documentStore.ts`
  - `src/editor/PageCanvas.tsx`
  - `src/styles/{globals.css,fonts.css,sheet.css}`
- **Scope:**
  1. Implement exact TypeScript interfaces in `src/types/ast.ts` and `src/types/ipc.ts` matching `SCHEMA_CONTRACT.md` §1.1–§1.8 1-to-1.
  2. Implement unit converters in `src/bridge/units.ts` (`twipsToPx`, `pxToTwips`, `twipsToMm`, `halfPointsToPt`, `ptToHalfPoints`).
  3. Build `useDocumentStore` (Zustand) holding `document` metadata/sections (`schemaVersion: 1`), `currentPath`, `isDirty`, `zoomPercent` (`50`–`200`), and actions for updating `PageSetup` (A4/Letter, Portrait/Landscape, margins, `defaultDirection`).
  4. Build `PageCanvas.tsx` + `sheet.css` + `fonts.css`:
     - Crisp elevated white page sheet centered on a subtle neutral desk background, dynamically sized from `pageSetup.widthTwips` / `heightTwips` and padded by `pageSetup.margins`, scaled smoothly by `zoomPercent`.
     - Configure clean Persian (`Vazirmatn`, `Tahoma` fallback) + Latin (`Inter`, `Liberation Serif`) typography stacks and `@media print` / `@page` rules.
- **Acceptance Criteria:**
  - [ ] Switching A4 <-> Letter and Portrait <-> Landscape updates physical sheet width/height (`793.7px × 1122.5px` for A4 Portrait at 100% zoom).
  - [ ] Visual page-break guide lines render accurately at exact printable content height intervals.
  - [ ] TypeScript strict mode (`tsc --noEmit`) passes with zero `any` types.
- **Verification Commands:**
  ```bash
  npm run build
  npx vitest run src/bridge/
  ```

---

### Wave 2 — OOXML Parser/Writer & TipTap BiDi Engine (Parallel)

#### `C-02` — `docx_parser` (Archive Reader, Style/Numbering Resolution, Streaming XML & BiDi)
- **Assigned Agent:** **Carbon**
- **Dependencies:** `C-01`, `H-02`
- **Owned Files:**
  - `src-tauri/src/docx_parser/{mod.rs,package.rs,metadata.rs,styles.rs,numbering.rs,relationships.rs,document_xml.rs,list_grouper.rs}`
- **Scope:**
  1. `package.rs`: Open `.docx` via `zip::ZipArchive`, enforce 64 MB max uncompressed part size and 2,048 max entries, and read XML parts cleanly.
  2. `metadata.rs`, `styles.rs`, `numbering.rs`, `relationships.rs`:
     - Extract `docProps/core.xml` metadata.
     - Resolve style hierarchy (`docDefaults`, `Normal`, `Heading1`..`Heading6`, character styles).
     - Map `abstractNum` + `num` entries into `ListKind` (`bullet` vs `ordered`) and `ListNumberFormat` (including `ListNumberFormat::Persian` for Persian/Arabic-Indic formats).
     - Map `r:id` hyperlink targets from `word/_rels/document.xml.rels`.
  3. `document_xml.rs` & `list_grouper.rs`:
     - Stream `word/document.xml` using `quick-xml::Reader`.
     - Parse sections (`<w:sectPr>`: `<w:pgSz>`, `<w:pgMar>`, `<w:bidi/>`), paragraphs (`<w:jc>`, `<w:bidi/>`, `<w:spacing>`, `<w:ind>`), runs (`<w:b>`, `<w:i>`, `<w:u>`, `<w:strike>`, `<w:color>`, `<w:highlight>`, `<w:rFonts w:ascii w:cs>`, `<w:sz>`, `<w:szCs>`, `<w:rtl/>`, `<w:br/>`, `<w:tab/>`), hyperlinks (`InlineNode::Hyperlink`), and tables (`<w:bidiVisual/>`, `<w:tblGrid>`, `<w:gridSpan>`, `<w:vMerge>`, `<w:shd>`, `<w:tcBorders>`).
     - Preserve `U+200C` (ZWNJ) and `xml:space="preserve"` text verbatim; coalesce adjacent runs with identical `TextRunStyle`.
     - Reconstruct hierarchical `BlockNode::List` trees from flat `<w:numPr>` paragraphs.
- **Acceptance Criteria:**
  - [ ] Parses all 4 valid fixtures from `H-02` into valid `KaghazDocument` ASTs passing `validate_document()`.
  - [ ] Correctly returns `AppError` with `AppErrorCode::InvalidZip`, `MissingPart`, or `MalformedOoxml` on all corrupted fixtures without panicking (`unwrap()` forbidden in parser paths).
  - [ ] Preserves Persian RTL flags, `cs_font_family`, and `U+200C` characters with 100% accuracy.
- **Verification Commands:**
  ```bash
  cd src-tauri && cargo test docx_parser
  ```

---

#### `C-03` — `docx_writer` (ECMA-376 OOXML Generator, BiDi Complex-Script Tags & Atomic Save)
- **Assigned Agent:** **Carbon**
- **Dependencies:** `C-01`
- **Owned Files:**
  - `src-tauri/src/docx_writer/{mod.rs,package.rs,content_types.rs,relationships.rs,metadata_xml.rs,styles_xml.rs,numbering_xml.rs,document_xml.rs}`
- **Scope:**
  1. Validate input `KaghazDocument` via `document_model::validate::validate_document` before writing.
  2. Emit standards-compliant OOXML parts using `quick-xml::Writer`:
     - `[Content_Types].xml`, `_rels/.rels`, `docProps/core.xml`, `docProps/app.xml`, `word/styles.xml`, `word/numbering.xml` (when lists exist), `word/_rels/document.xml.rels` (when hyperlinks exist), and `word/document.xml`.
  3. Enforce BiDi & Complex-Script OOXML invariants:
     - Resolve `TextDirection::Auto` via UAX #9 first-strong character check when emitting `<w:bidi/>` so external Word viewers display auto-RTL paragraphs right-aligned.
     - Always emit paired `<w:sz>` + `<w:szCs>` and `<w:rFonts w:ascii="..." w:hAnsi="..." w:cs="..."/>`.
     - Emit `xml:space="preserve"` on `<w:t>` whenever runs contain leading/trailing/repeated spaces, and keep `U+200C` uncorrupted in UTF-8 XML output.
     - Flatten nested `BlockNode::List` items into `<w:pPr><w:numPr><w:ilvl/><w:numId/></w:numPr></w:pPr>`.
     - Emit `<w:bidiVisual/>` on RTL tables and guarantee every `<w:tc>` contains at least one `<w:p>`.
  4. `write_docx_path`: Write ZIP archive to a sibling `.kaghaz-tmp-<uuid>.docx` file in the target directory, `sync_all()`, and atomically `std::fs::rename` over destination `path` so a crash never corrupts an existing user document.
- **Acceptance Criteria:**
  - [ ] Generated `.docx` archives contain well-formed XML across every internal part and pass `docx_parser::parse_docx_bytes` cleanly.
  - [ ] Persian runs emit `<w:rtl/>`, `<w:szCs/>`, and `w:cs` font attributes; RTL tables emit `<w:bidiVisual/>`.
  - [ ] Atomic save leaves no orphan `.kaghaz-tmp-*` files on success or simulated failure.
- **Verification Commands:**
  ```bash
  cd src-tauri && cargo test docx_writer
  ```

---

#### `N-02` — TipTap Editor Core & First-Class Bidirectional (RTL/LTR) Extensions
- **Assigned Agent:** **Neon**
- **Dependencies:** `N-01`
- **Owned Files:**
  - `src/editor/bidi/{detectDirection.ts,persianInput.ts}`
  - `src/editor/extensions/{index.ts,TextDirection.ts,TypographyMarks.ts,ParagraphLayout.ts,ListConfig.ts,TableConfig.ts}`
  - `src/editor/KaghazEditor.tsx`
- **Scope:**
  1. `detectDirection.ts`: Implement fast UAX #9 first-strong directional character scanner (recognizing Arabic/Persian Unicode blocks `U+0600..U+06FF`, `U+0750..U+077F`, `U+08A0..U+08FF`, `U+FB50..U+FDFF`, `U+FE70..U+FEFF` as `"rtl"` and Latin/Cyrillic/Greek as `"ltr"`).
  2. `persianInput.ts`: TipTap plugin mapping `Shift+Space` -> `U+200C` (Zero-Width Non-Joiner) cleanly within undo history.
  3. `TextDirection.ts`: Custom TipTap extension adding `dir: "ltr" | "rtl" | "auto"` attribute to `paragraph`, `heading`, `bulletList`, `orderedList`, and `tableCell`, plus commands `setTextDirection("rtl" | "ltr" | "auto")` and standard shortcuts (`Mod-Shift-Right` -> RTL, `Mod-Shift-Left` -> LTR). When `dir === "auto"`, dynamically computes visual `dir` attribute via `detectDirection`.
  4. `TypographyMarks.ts`, `ParagraphLayout.ts`, `ListConfig.ts`, `TableConfig.ts`:
     - Marks for `fontFamily` + `csFontFamily`, `fontSizePt`, `underline` style variants, `script` (`"normal" | "superscript" | "subscript"`), foreground `color`, `backgroundColor` (highlight/shading), inline `direction`, and hyperlinks (`@tiptap/extension-link` mapping to `HyperlinkInline`).
     - Node attributes for paragraph `alignment`, `spacing` (`beforeTwips`, `afterTwips`, `line`), `indent`, list `numberFormat` (`ListNumberFormat`, including CSS `"persian"` counter style `list-style-type: persian`), and table `bidiVisual` + cell `backgroundColor`/`colSpan`/`rowSpan`.
- **Acceptance Criteria:**
  - [ ] Typing a Persian sentence into an `"auto"` paragraph automatically sets `dir="rtl"` and aligns to the right; starting an English paragraph aligns to the left.
  - [ ] `Shift+Space` inserts `U+200C` (`\u200c`) at the cursor; `Ctrl+Shift+Right` / `Ctrl+Shift+Left` switches paragraph direction explicitly.
  - [ ] Mixed inline English snippets inside Persian RTL paragraphs (`ویندوز ۱۱ با Tauri v2 ساخته شده است`) render without punctuation or bracket scrambling.
- **Verification Commands:**
  ```bash
  npm run build
  npx vitest run src/editor/
  ```

---

#### `N-03` — Lossless AST <-> TipTap Bridge, Ribbon Toolbar & Status Bar
- **Assigned Agent:** **Neon**
- **Dependencies:** `N-02`
- **Owned Files:**
  - `src/bridge/{astToTipTap.ts,tipTapToAst.ts}`
  - `src/components/TitleBar/DocumentHeader.tsx`
  - `src/components/Ribbon/{RibbonToolbar.tsx,TypographyGroup.tsx,ParagraphGroup.tsx,InsertGroup.tsx,PageLayoutGroup.tsx}`
  - `src/components/StatusBar/StatusBar.tsx`
  - `src/App.tsx`
- **Scope:**
  1. Implement pure, bidirectional converters `astToTipTap(doc: KaghazDocument)` and `tipTapToAst(editorJson: JSONContent, baseDoc: KaghazDocument): KaghazDocument`.
  2. Build a crisp, modern desktop UI in Tailwind CSS:
     - `DocumentHeader`: Document filename, unsaved indicator, New / Open / Save / Save As buttons, Undo / Redo.
     - `RibbonToolbar`:
       - **Home Tab:** Font family selector (with Persian + Latin presets), font size selector (`8pt`–`72pt`, bound to `fontSizePt`), Bold/Italic/Underline/Strikethrough/Sub/Sup, Text & Highlight color pickers, explicit **RTL (`¶←`) / LTR (`→¶`) / Auto** toggle buttons, Start/Center/End/Justify alignment, line-spacing menu (`1.0`, `1.15`, `1.5`, `2.0`), Bullet & Ordered (`decimal` 1,2,3 / `persian` ۱,۲,۳) list toggles, Heading 1–3 style pills.
       - **Insert Tab:** Interactive `N×M` Table picker (inheriting active `rtl`/`ltr` for `bidiVisual`), row/column insert/delete contextual controls, Horizontal Rule, Page Break, Hyperlink dialog.
       - **Layout Tab:** Paper size (`A4` / `Letter`), Orientation (`Portrait` / `Landscape`), Margin presets (`Normal`, `Narrow`, `Wide`), Page Direction (`defaultDirection`: `RTL` / `LTR`).
     - `StatusBar`: Live word & character counter, active block direction indicator (`RTL` / `LTR`), paper preset label, and Zoom slider (`50%`–`200%`).
- **Acceptance Criteria:**
  - [ ] `tipTapToAst(astToTipTap(sampleDoc), sampleDoc)` preserves headings, paragraphs, BiDi directions, marks (`fontSizePt`, `csFontFamily`, etc.), hyperlinks, nested lists (`persian` & `decimal`), and tables losslessly in unit tests.
  - [ ] Ribbon buttons accurately reflect active cursor selection state (active bold, `fontSizePt`, heading level, RTL/LTR state).
- **Verification Commands:**
  ```bash
  npm run build
  npx vitest run src/bridge/
  ```

---

### Wave 3 — Tauri IPC Integration & End-to-End Verification

#### `C-04` — Tauri v2 IPC Commands, Native File Dialogs & Frontend Wiring
- **Assigned Agent:** **Carbon** *(coordinating minor hook call in `App.tsx` with Neon)*
- **Dependencies:** `C-02`, `C-03`, `N-03`
- **Owned Files:**
  - `src-tauri/src/commands/{mod.rs,document_cmds.rs,state.rs}`
  - `src-tauri/src/lib.rs`
  - `src/services/tauriClient.ts`
- **Scope:**
  1. Implement `new_document`, `open_docx`, and `save_docx` async Tauri commands in `src-tauri/src/commands/document_cmds.rs` (returning `Result<..., AppError>` with `DocumentSession`, `SaveDocumentRequest`, and `SaveDocumentResponse` per `SCHEMA_CONTRACT.md` §1.8 & §2.8) using `tokio::task::spawn_blocking` for heavy disk/ZIP operations so the async runtime never blocks.
  2. Register `SessionState` and `tauri::generate_handler![new_document, open_docx, save_docx]` in `src-tauri/src/lib.rs`.
  3. Implement `src/services/tauriClient.ts`:
     - Typed `invoke("new_document" | "open_docx" | "save_docx")` wrappers + `@tauri-apps/plugin-dialog` `open({ filters: [{ name: "Word Document", extensions: ["docx"] }] })` and `save(...)` helpers.
     - Wire keyboard shortcuts (`Ctrl/Cmd+N`, `Ctrl/Cmd+O`, `Ctrl/Cmd+S`, `Ctrl/Cmd+Shift+S`) and non-blocking error toast banners for `AppErrorPayload`.
- **Acceptance Criteria:**
  - [ ] Opening a `.docx` file from disk populates the TipTap canvas, document title, and A4/Letter page setup.
  - [ ] Saving writes a valid `.docx` file to disk, clears `isDirty`, and re-opening that saved file reproduces the exact edited content and formatting.
  - [ ] Attempting to open a corrupted `.docx` surfaces a clean user-facing `AppErrorPayload` notification without crashing or freezing the window.
- **Verification Commands:**
  ```bash
  cd src-tauri && cargo check --all-targets
  cd src-tauri && cargo test
  npm run build
  ```

---

#### `H-03` — Comprehensive Round-Trip QA, BiDi/ZWNJ Torture Tests & Release Gate
- **Assigned Agent:** **Hydrogen**
- **Dependencies:** `C-04`
- **Owned Files:**
  - `src-tauri/tests/{parser_tests.rs,writer_tests.rs,roundtrip_tests.rs}`
  - `src/__tests__/bidi_bridge_roundtrip.test.ts`
- **Scope:**
  1. `roundtrip_tests.rs`: Execute `AST -> write_docx_bytes -> parse_docx_bytes -> AST'` across:
     - Multi-paragraph Persian + English technical documents with multiple `U+200C` (ZWNJ) occurrences, `U+200E`/`U+200F` marks, leading/trailing spaces, external hyperlinks (`InlineNode::Hyperlink`), and dual `Inter` + `Vazirmatn` fonts.
     - Multi-level nested bullet and Persian-numbered lists (`ListNumberFormat::Persian`).
     - RTL (`bidi_visual: true`) and LTR tables with `col_span`, `row_span`, header rows, and cell background hex colors.
     - Multi-section documents (Section 1 A4 Portrait + Section 2 A4 Landscape).
  2. Performance benchmark sanity test in Rust: Verify parsing and writing a 50-page (~25,000-word) mixed RTL/LTR `.docx` completes in `< 150 ms` in debug/test mode (`< 30 ms` release).
  3. `bidi_bridge_roundtrip.test.ts`: End-to-end TypeScript test verifying `JSON AST (from SCHEMA_CONTRACT.md §4) -> astToTipTap -> tipTapToAst` structural equality and UAX #9 edge cases (numbers/punctuation before first strong character, e.g., `"1. سلام دنیا"` -> `"rtl"`, `"2026 - Project Kaghaz"` -> `"ltr"`).
- **Acceptance Criteria:**
  - [ ] 100% of Rust unit, parser, writer, error, and round-trip integration tests pass (`cargo test`).
  - [ ] 100% of Frontend Vitest suites and TypeScript production builds pass (`npm test && npm run build`).
  - [ ] Zero `clippy` warnings (`cargo clippy --all-targets -- -D warnings`).
- **Verification Commands:**
  ```bash
  cd src-tauri && cargo test --all-targets
  cd src-tauri && cargo clippy --all-targets -- -D warnings
  npm test
  npm run build
  ```
