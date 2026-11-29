import { Minus, Plus } from "lucide-react";
import { useDocumentStore } from "../../store/documentStore";
import type { PageOrientation, PageSizePreset } from "../../types/ast";
import { ZOOM_CONFIG, type DocumentStats } from "../../types/ui";

export interface StatusBarProps {
  stats: DocumentStats;
}

const PRESET_LABELS: Record<PageSizePreset, string> = {
  a4: "A4",
  letter: "US Letter",
  legal: "US Legal",
  custom: "Custom",
};

const ORIENTATION_LABELS: Record<PageOrientation, string> = {
  portrait: "Portrait",
  landscape: "Landscape",
};

export function StatusBar({ stats }: StatusBarProps) {
  const activeDirection = useDocumentStore((state) => state.activeDirection);
  const zoomPercent = useDocumentStore((state) => state.zoomPercent);
  const setZoomPercent = useDocumentStore((state) => state.setZoomPercent);
  const pageSetup = useDocumentStore(
    (state) => state.document.sections[0]?.pageSetup,
  );

  const directionBadge =
    activeDirection === "rtl"
      ? "RTL ¶←"
      : activeDirection === "ltr"
        ? "LTR →¶"
        : "Auto BiDi";

  const pageLabel = pageSetup
    ? `${PRESET_LABELS[pageSetup.preset]} · ${ORIENTATION_LABELS[pageSetup.orientation]}`
    : "A4 · Portrait";

  return (
    <footer
      className="kaghaz-no-print flex h-7 shrink-0 items-center justify-between border-t border-slate-200 bg-slate-50 px-3 text-[11px] text-slate-600 select-none"
      data-testid="status-bar"
    >
      {/* Left: Word / Char Counts + Active BiDi + Page Preset */}
      <div className="flex items-center gap-3">
        <span data-testid="word-char-count">
          {stats.wordCount} {stats.wordCount === 1 ? "word" : "words"} ·{" "}
          {stats.characterCount}{" "}
          {stats.characterCount === 1 ? "char" : "chars"}
        </span>

        <span className="h-3.5 w-px bg-slate-300" />

        <span
          className={`rounded px-1.5 py-0.5 text-[10px] font-medium ${
            activeDirection === "rtl"
              ? "bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200"
              : "bg-slate-200/70 text-slate-700"
          }`}
          data-testid="active-direction-badge"
        >
          {directionBadge}
        </span>

        <span className="hidden text-slate-500 sm:inline" data-testid="page-setup-badge">
          {pageLabel}
        </span>
      </div>

      {/* Right: Zoom Controls */}
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => setZoomPercent(zoomPercent - ZOOM_CONFIG.step)}
          disabled={zoomPercent <= ZOOM_CONFIG.min}
          className="rounded p-0.5 text-slate-600 hover:bg-slate-200 disabled:opacity-35"
          title="Zoom Out (Ctrl+-)"
          aria-label="Zoom Out"
        >
          <Minus className="h-3 w-3" />
        </button>

        <input
          type="range"
          min={ZOOM_CONFIG.min}
          max={ZOOM_CONFIG.max}
          step={5}
          value={zoomPercent}
          onChange={(e) => setZoomPercent(Number(e.target.value))}
          aria-label="Zoom Percentage"
          className="h-1 w-24 cursor-pointer accent-blue-600"
        />

        <button
          type="button"
          onClick={() => setZoomPercent(zoomPercent + ZOOM_CONFIG.step)}
          disabled={zoomPercent >= ZOOM_CONFIG.max}
          className="rounded p-0.5 text-slate-600 hover:bg-slate-200 disabled:opacity-35"
          title="Zoom In (Ctrl+=)"
          aria-label="Zoom In"
        >
          <Plus className="h-3 w-3" />
        </button>

        <button
          type="button"
          onClick={() => setZoomPercent(ZOOM_CONFIG.defaultPercent)}
          className="w-11 rounded px-1 py-0.5 text-center font-mono text-[11px] font-medium text-slate-700 hover:bg-slate-200"
          title="Reset Zoom to 100% (Ctrl+0)"
          data-testid="zoom-percent-label"
        >
          {zoomPercent}%
        </button>
      </div>
    </footer>
  );
}
