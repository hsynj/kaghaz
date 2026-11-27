import type { Editor } from "@tiptap/react";
import {
  ArrowLeftRight,
  Columns3,
  ImagePlus,
  Link2,
  Link2Off,
  Minus,
  Pilcrow,
  Plus,
  Rows3,
  SplitSquareVertical,
  Table2,
  Trash2,
} from "lucide-react";
import { useRef, useState, type ChangeEvent } from "react";
import { pxToTwips } from "../../bridge/units";
import { useDocumentStore } from "../../store/documentStore";

export interface InsertGroupProps {
  editor: Editor | null;
}

const MAX_GRID_SIZE = 6;

export function InsertGroup({ editor }: InsertGroupProps) {
  const activeDirection = useDocumentStore((state) => state.activeDirection);

  const [tablePickerOpen, setTablePickerOpen] = useState(false);
  const [hoveredCell, setHoveredCell] = useState<{ rows: number; cols: number }>({
    rows: 3,
    cols: 3,
  });

  const [linkModalOpen, setLinkModalOpen] = useState(false);
  const [linkHref, setLinkHref] = useState("https://");
  const [linkTooltip, setLinkTooltip] = useState("");
  const imageInputRef = useRef<HTMLInputElement | null>(null);

  const inTable = editor?.isActive("table") ?? false;
  const inLink = editor?.isActive("link") ?? false;
  const currentTableBidi =
    ((editor?.getAttributes("table") ?? {}) as { bidiVisual?: boolean })
      .bidiVisual === true;

  const insertTableGrid = (rows: number, cols: number) => {
    setTablePickerOpen(false);
    if (!editor) return;
    const isRtl = activeDirection === "rtl";
    const inserted = editor
      .chain()
      .focus()
      .insertTable({ rows, cols, withHeaderRow: true })
      .run();
    if (inserted && isRtl) {
      editor.chain().focus().setTableBidiVisual(true).run();
    }
  };

  const openLinkEditor = () => {
    if (!editor) return;
    const attrs = editor.getAttributes("link") as {
      href?: string;
      tooltip?: string | null;
    };
    setLinkHref(attrs.href ?? "https://");
    setLinkTooltip(attrs.tooltip ?? "");
    setLinkModalOpen((prev) => !prev);
  };

  const applyLink = () => {
    if (!editor) return;
    const trimmedHref = linkHref.trim();
    if (!trimmedHref) {
      editor.chain().focus().unsetLink().run();
      setLinkModalOpen(false);
      return;
    }

    const attrs: { href: string; title?: string | null } = {
      href: trimmedHref,
      title: linkTooltip.trim() || null,
    };

    editor.chain().focus().setLink(attrs).run();
    if (linkTooltip.trim()) {
      editor
        .chain()
        .focus()
        .updateAttributes("link", { tooltip: linkTooltip.trim() })
        .run();
    }
    setLinkModalOpen(false);
  };

  const handleImageFileChange = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file || !editor) return;

    const mimeType = file.type || "image/png";
    const alt = file.name.replace(/\.[^.]+$/, "");
    const reader = new FileReader();

    reader.onload = () => {
      const dataUri = typeof reader.result === "string" ? reader.result : "";
      if (!dataUri) return;

      const probe = new window.Image();
      let settled = false;
      const insertWithDimensions = (natW: number, natH: number) => {
        if (settled) return;
        settled = true;
        const maxWidthPx = 600;
        const clampedW = natW > 0 ? Math.min(natW, maxWidthPx) : 320;
        const clampedH =
          natW > 0 && natH > 0 ? Math.round((natH * clampedW) / natW) : 240;

        editor
          .chain()
          .focus()
          .insertKaghazImage({
            src: dataUri,
            mimeType,
            widthTwips: pxToTwips(clampedW),
            heightTwips: pxToTwips(clampedH),
            alt,
          })
          .run();
      };

      probe.onload = () => {
        insertWithDimensions(probe.naturalWidth, probe.naturalHeight);
      };
      probe.onerror = () => {
        insertWithDimensions(320, 240);
      };
      probe.src = dataUri;
      // Fallback for environments where Data URI onload is deferred
      if (probe.complete && probe.naturalWidth > 0) {
        insertWithDimensions(probe.naturalWidth, probe.naturalHeight);
      }
    };

    reader.readAsDataURL(file);
  };

  const actionButtonClass =
    "inline-flex h-8 items-center gap-1.5 rounded border border-slate-200 bg-white px-2.5 text-xs font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-40";

  return (
    <div className="flex flex-wrap items-center gap-2">
      {/* Table Picker */}
      <div className="relative">
        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => setTablePickerOpen((prev) => !prev)}
          className={actionButtonClass}
          title="Insert Table"
        >
          <Table2 className="h-3.5 w-3.5 text-blue-600" />
          <span>Table</span>
        </button>

        {tablePickerOpen && (
          <div
            className="absolute top-full left-0 z-50 mt-1 w-max min-w-[180px] rounded-lg border border-slate-200 bg-white p-3 shadow-lg"
            data-testid="table-picker-popover"
            onMouseLeave={() => setTablePickerOpen(false)}
          >
            <div className="mb-2 flex items-center justify-between gap-2 text-[11px] font-medium whitespace-nowrap text-slate-600">
              <span className="whitespace-nowrap">
                Insert {hoveredCell.rows} × {hoveredCell.cols} Table
              </span>
              {activeDirection === "rtl" && (
                <span className="shrink-0 rounded bg-blue-50 px-1.5 py-0.5 text-[10px] text-blue-700">
                  RTL
                </span>
              )}
            </div>
            <div className="grid w-max grid-cols-6 gap-1">
              {Array.from({ length: MAX_GRID_SIZE * MAX_GRID_SIZE }, (_, idx) => {
                const row = Math.floor(idx / MAX_GRID_SIZE) + 1;
                const col = (idx % MAX_GRID_SIZE) + 1;
                const active = row <= hoveredCell.rows && col <= hoveredCell.cols;
                return (
                  <button
                    key={`${row}-${col}`}
                    type="button"
                    aria-label={`Insert ${row} by ${col} table`}
                    onMouseDown={(e) => e.preventDefault()}
                    onMouseEnter={() => setHoveredCell({ rows: row, cols: col })}
                    onClick={() => insertTableGrid(row, col)}
                    className={`h-5 w-5 shrink-0 rounded-[3px] border transition-colors ${
                      active
                        ? "border-blue-500 bg-blue-100"
                        : "border-slate-300 bg-slate-50 hover:border-blue-400"
                    }`}
                  />
                );
              })}
            </div>
          </div>
        )}
      </div>

      {/* Contextual Table Controls */}
      {inTable && (
        <div className="flex items-center gap-1 rounded border border-blue-200 bg-blue-50/50 px-1.5 py-0.5">
          <button
            type="button"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().addRowAfter().run()}
            className="inline-flex h-6 items-center gap-1 rounded px-1.5 text-[11px] text-slate-700 hover:bg-white"
            title="Add Row Below"
          >
            <Rows3 className="h-3 w-3" />
            <Plus className="h-2.5 w-2.5" />
          </button>
          <button
            type="button"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().deleteRow().run()}
            className="inline-flex h-6 items-center gap-1 rounded px-1.5 text-[11px] text-slate-700 hover:bg-white"
            title="Delete Row"
          >
            <Rows3 className="h-3 w-3 text-rose-600" />
            <span>−</span>
          </button>
          <button
            type="button"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().addColumnAfter().run()}
            className="inline-flex h-6 items-center gap-1 rounded px-1.5 text-[11px] text-slate-700 hover:bg-white"
            title="Add Column After"
          >
            <Columns3 className="h-3 w-3" />
            <Plus className="h-2.5 w-2.5" />
          </button>
          <button
            type="button"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().deleteColumn().run()}
            className="inline-flex h-6 items-center gap-1 rounded px-1.5 text-[11px] text-slate-700 hover:bg-white"
            title="Delete Column"
          >
            <Columns3 className="h-3 w-3 text-rose-600" />
            <span>−</span>
          </button>
          <button
            type="button"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() =>
              editor?.chain().focus().setTableBidiVisual(!currentTableBidi).run()
            }
            className={`inline-flex h-6 items-center gap-1 rounded px-1.5 text-[11px] font-medium ${
              currentTableBidi
                ? "bg-blue-600 text-white"
                : "text-slate-700 hover:bg-white"
            }`}
            title="Toggle RTL Table Column Order (bidiVisual)"
          >
            <ArrowLeftRight className="h-3 w-3" />
            <span>RTL Table</span>
          </button>
          <button
            type="button"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().deleteTable().run()}
            className="inline-flex h-6 items-center gap-1 rounded px-1.5 text-[11px] text-rose-600 hover:bg-white"
            title="Delete Table"
          >
            <Trash2 className="h-3 w-3" />
          </button>
        </div>
      )}

      <div className="h-6 w-px bg-slate-200" />

      {/* Embedded Image Picker */}
      <input
        ref={imageInputRef}
        type="file"
        accept=".png,.jpg,.jpeg,.webp,.gif,image/png,image/jpeg,image/webp,image/gif"
        onChange={handleImageFileChange}
        className="hidden"
        data-testid="insert-image-input"
      />
      <button
        type="button"
        disabled={!editor}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => imageInputRef.current?.click()}
        className={actionButtonClass}
        title="Insert Image (.png, .jpg, .webp, .gif)"
      >
        <ImagePlus className="h-3.5 w-3.5 text-blue-600" />
        <span>Image</span>
      </button>

      {/* Hyperlink Dialog Trigger */}
      <div className="relative flex items-center gap-1">
        <button
          type="button"
          disabled={!editor}
          onClick={openLinkEditor}
          className={`${actionButtonClass} ${inLink ? "border-blue-300 bg-blue-50 text-blue-700" : ""}`}
          title="Insert or Edit Hyperlink"
        >
          <Link2 className="h-3.5 w-3.5 text-blue-600" />
          <span>Hyperlink</span>
        </button>

        {inLink && (
          <button
            type="button"
            onClick={() => editor?.chain().focus().unsetLink().run()}
            className={actionButtonClass}
            title="Remove Hyperlink"
          >
            <Link2Off className="h-3.5 w-3.5 text-rose-600" />
          </button>
        )}

        {linkModalOpen && (
          <div className="absolute top-full left-0 z-50 mt-1 w-72 rounded-lg border border-slate-200 bg-white p-3 shadow-lg">
            <div className="mb-2 text-xs font-semibold text-slate-800">
              Hyperlink Target
            </div>
            <div className="flex flex-col gap-2">
              <input
                type="url"
                value={linkHref}
                onChange={(e) => setLinkHref(e.target.value)}
                placeholder="https://example.com"
                className="h-7 rounded border border-slate-300 px-2 text-xs text-slate-800 focus:border-blue-500 focus:outline-none"
              />
              <input
                type="text"
                value={linkTooltip}
                onChange={(e) => setLinkTooltip(e.target.value)}
                placeholder="Tooltip (optional)"
                className="h-7 rounded border border-slate-300 px-2 text-xs text-slate-800 focus:border-blue-500 focus:outline-none"
              />
              <div className="flex justify-end gap-1.5 pt-1">
                <button
                  type="button"
                  onClick={() => setLinkModalOpen(false)}
                  className="rounded px-2.5 py-1 text-xs text-slate-600 hover:bg-slate-100"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={applyLink}
                  className="rounded bg-blue-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-blue-700"
                >
                  Apply
                </button>
              </div>
            </div>
          </div>
        )}
      </div>

      <div className="h-6 w-px bg-slate-200" />

      {/* Page Break, Horizontal Rule & Tab */}
      <button
        type="button"
        disabled={!editor}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => editor?.chain().focus().togglePageBreakBefore().run()}
        className={actionButtonClass}
        title="Toggle Page Break Before Current Paragraph"
      >
        <SplitSquareVertical className="h-3.5 w-3.5 text-slate-600" />
        <span>Page Break</span>
      </button>

      <button
        type="button"
        disabled={!editor}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => editor?.chain().focus().setHorizontalRule().run()}
        className={actionButtonClass}
        title="Insert Horizontal Divider"
      >
        <Minus className="h-3.5 w-3.5 text-slate-600" />
        <span>Divider</span>
      </button>

      <button
        type="button"
        disabled={!editor}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => editor?.chain().focus().insertTab().run()}
        className={actionButtonClass}
        title="Insert Tab Stop"
      >
        <Pilcrow className="h-3.5 w-3.5 text-slate-600" />
        <span>Tab</span>
      </button>
    </div>
  );
}
