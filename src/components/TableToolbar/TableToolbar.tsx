import type { Editor } from "@tiptap/react";
import { useEffect, useReducer, type MouseEvent as ReactMouseEvent } from "react";
import type { TableStylePreset } from "../../editor/extensions/TableConfig";

const TABLE_STYLE_OPTIONS: Array<{ value: TableStylePreset; label: string }> = [
  { value: "grid", label: "Grid" },
  { value: "striped", label: "Striped" },
  { value: "modern-blue", label: "Modern Blue" },
  { value: "dark-header", label: "Dark Header" },
  { value: "minimal", label: "Minimal" },
];

export interface TableToolbarProps {
  editor: Editor | null;
}

function preventFocusLoss(event: ReactMouseEvent<HTMLButtonElement>) {
  event.preventDefault();
}

export function TableToolbar({ editor }: TableToolbarProps) {
  const [, forceUpdate] = useReducer((count: number) => count + 1, 0);

  useEffect(() => {
    if (!editor || editor.isDestroyed) {
      return;
    }
    const handleUpdate = () => {
      forceUpdate();
    };
    editor.on("selectionUpdate", handleUpdate);
    editor.on("transaction", handleUpdate);
    return () => {
      editor.off("selectionUpdate", handleUpdate);
      editor.off("transaction", handleUpdate);
    };
  }, [editor]);

  if (!editor || editor.isDestroyed || !editor.isEditable || !editor.isActive("table")) {
    return null;
  }

  const canAddRowBefore = editor.can().addRowBefore();
  const canAddRowAfter = editor.can().addRowAfter();
  const canDeleteRow = editor.can().deleteRow();

  const canAddColumnBefore = editor.can().addColumnBefore();
  const canAddColumnAfter = editor.can().addColumnAfter();
  const canDeleteColumn = editor.can().deleteColumn();

  const canMergeCells = editor.can().mergeCells();
  const canSplitCell = editor.can().splitCell();
  const canToggleHeaderRow = editor.can().toggleHeaderRow();
  const canDeleteTable = editor.can().deleteTable();
  const isHeaderActive = editor.isActive("tableHeader");
  const rawTableStyle = editor.getAttributes("table").tableStyle;
  const currentTableStyle: TableStylePreset =
    rawTableStyle === "striped" ||
    rawTableStyle === "modern-blue" ||
    rawTableStyle === "dark-header" ||
    rawTableStyle === "minimal"
      ? rawTableStyle
      : "grid";

  return (
    <div
      className="kaghaz-table-toolbar kaghaz-no-print"
      role="toolbar"
      aria-label="Table tools"
    >
      <span className="kaghaz-table-toolbar-label">Table</span>

      <div className="kaghaz-table-toolbar-group" role="group" aria-label="Rows">
        <button
          type="button"
          className="kaghaz-table-toolbar-btn"
          title="Add Row Above"
          aria-label="Add Row Above"
          disabled={!canAddRowBefore}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().addRowBefore().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="2" y="8" width="12" height="5.5" rx="1" />
            <path d="M8 2v4M6 4h4" />
          </svg>
          <span>Row Above</span>
        </button>

        <button
          type="button"
          className="kaghaz-table-toolbar-btn"
          title="Add Row Below"
          aria-label="Add Row Below"
          disabled={!canAddRowAfter}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().addRowAfter().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="2" y="2.5" width="12" height="5.5" rx="1" />
            <path d="M8 10v4M6 12h4" />
          </svg>
          <span>Row Below</span>
        </button>

        <button
          type="button"
          className="kaghaz-table-toolbar-btn kaghaz-table-toolbar-btn--danger"
          title="Delete Row"
          aria-label="Delete Row"
          disabled={!canDeleteRow}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().deleteRow().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="2" y="4.5" width="12" height="7" rx="1" />
            <path d="M6 8h4" />
          </svg>
          <span>Del Row</span>
        </button>
      </div>

      <span className="kaghaz-table-toolbar-sep" aria-hidden="true" />

      <div className="kaghaz-table-toolbar-group" role="group" aria-label="Columns">
        <button
          type="button"
          className="kaghaz-table-toolbar-btn"
          title="Add Column Before"
          aria-label="Add Column Before"
          disabled={!canAddColumnBefore}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().addColumnBefore().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="8" y="2" width="5.5" height="12" rx="1" />
            <path d="M4 6v4M2 8h4" />
          </svg>
          <span>Col Before</span>
        </button>

        <button
          type="button"
          className="kaghaz-table-toolbar-btn"
          title="Add Column After"
          aria-label="Add Column After"
          disabled={!canAddColumnAfter}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().addColumnAfter().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="2.5" y="2" width="5.5" height="12" rx="1" />
            <path d="M12 6v4M10 8h4" />
          </svg>
          <span>Col After</span>
        </button>

        <button
          type="button"
          className="kaghaz-table-toolbar-btn kaghaz-table-toolbar-btn--danger"
          title="Delete Column"
          aria-label="Delete Column"
          disabled={!canDeleteColumn}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().deleteColumn().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="4.5" y="2" width="7" height="12" rx="1" />
            <path d="M6.5 8h3" />
          </svg>
          <span>Del Col</span>
        </button>
      </div>

      <span className="kaghaz-table-toolbar-sep" aria-hidden="true" />

      <div className="kaghaz-table-toolbar-group" role="group" aria-label="Cells and Table">
        <button
          type="button"
          className="kaghaz-table-toolbar-btn"
          title="Merge Cells"
          aria-label="Merge Cells"
          disabled={!canMergeCells}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().mergeCells().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="2" y="3" width="12" height="10" rx="1" />
            <path d="M6 8h4M7.5 6.5L6 8l1.5 1.5M8.5 6.5L10 8l-1.5 1.5" />
          </svg>
          <span>Merge</span>
        </button>

        <button
          type="button"
          className="kaghaz-table-toolbar-btn"
          title="Split Cell"
          aria-label="Split Cell"
          disabled={!canSplitCell}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().splitCell().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="2" y="3" width="12" height="10" rx="1" />
            <path d="M8 3v10" />
          </svg>
          <span>Split</span>
        </button>

        <button
          type="button"
          className={`kaghaz-table-toolbar-btn${isHeaderActive ? " is-active" : ""}`}
          title="Toggle Header Row"
          aria-label="Toggle Header Row"
          aria-pressed={isHeaderActive}
          disabled={!canToggleHeaderRow}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().toggleHeaderRow().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <rect x="2" y="2.5" width="12" height="11" rx="1" />
            <path d="M2 6.5h12" />
            <rect x="2" y="2.5" width="12" height="4" fill="currentColor" fillOpacity="0.2" stroke="none" />
          </svg>
          <span>Header Row</span>
        </button>

        <label className="kaghaz-table-style-control">
          <span className="kaghaz-table-style-label">Style</span>
          <select
            className="kaghaz-table-style-select"
            aria-label="Table Style"
            value={currentTableStyle}
            onChange={(event) => {
              editor
                .chain()
                .focus()
                .setTableStyle(event.target.value as TableStylePreset)
                .run();
            }}
          >
            {TABLE_STYLE_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>

        <button
          type="button"
          className="kaghaz-table-toolbar-btn kaghaz-table-toolbar-btn--danger"
          title="Delete Table"
          aria-label="Delete Table"
          disabled={!canDeleteTable}
          onMouseDown={preventFocusLoss}
          onClick={() => editor.chain().focus().deleteTable().run()}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <path d="M3 4.5h10" />
            <path d="M6 4.5V3h4v1.5" />
            <path d="M4.5 4.5l.6 8.2a1 1 0 0 0 1 .8h3.8a1 1 0 0 0 1-.8l.6-8.2" />
          </svg>
          <span>Delete Table</span>
        </button>
      </div>
    </div>
  );
}

export default TableToolbar;
