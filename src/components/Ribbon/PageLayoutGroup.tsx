import {
  FileText,
  Hash,
  RectangleHorizontal,
  RectangleVertical,
} from "lucide-react";
import { useDocumentStore } from "../../store/documentStore";
import type {
  PageMargins,
  PageNumberFormat,
  PageSizePreset,
  TextDirection,
} from "../../types/ast";
import type { MarginPresetSpec } from "../../types/ui";

const MARGIN_PRESETS: MarginPresetSpec[] = [
  {
    id: "normal",
    label: 'Normal (1")',
    margins: {
      topTwips: 1440,
      rightTwips: 1440,
      bottomTwips: 1440,
      leftTwips: 1440,
      headerTwips: 720,
      footerTwips: 720,
    },
  },
  {
    id: "narrow",
    label: 'Narrow (0.5")',
    margins: {
      topTwips: 720,
      rightTwips: 720,
      bottomTwips: 720,
      leftTwips: 720,
      headerTwips: 480,
      footerTwips: 480,
    },
  },
  {
    id: "wide",
    label: 'Wide (1.5")',
    margins: {
      topTwips: 1440,
      rightTwips: 2160,
      bottomTwips: 1440,
      leftTwips: 2160,
      headerTwips: 720,
      footerTwips: 720,
    },
  },
];

function marginsMatch(a: PageMargins, b: PageMargins): boolean {
  return (
    a.topTwips === b.topTwips &&
    a.rightTwips === b.rightTwips &&
    a.bottomTwips === b.bottomTwips &&
    a.leftTwips === b.leftTwips
  );
}

export function PageLayoutGroup() {
  const pageSetup = useDocumentStore(
    (state) => state.document.sections[0]?.pageSetup,
  );
  const setPagePreset = useDocumentStore((state) => state.setPagePreset);
  const setPageOrientation = useDocumentStore(
    (state) => state.setPageOrientation,
  );
  const setPageMargins = useDocumentStore((state) => state.setPageMargins);
  const setDefaultDirection = useDocumentStore(
    (state) => state.setDefaultDirection,
  );
  const updatePageSetup = useDocumentStore((state) => state.updatePageSetup);

  if (!pageSetup) {
    return null;
  }

  const buttonClass = (active: boolean) =>
    `inline-flex h-7 items-center gap-1.5 rounded border px-2.5 text-xs font-medium transition-colors ${
      active
        ? "border-blue-300 bg-blue-50 text-blue-700"
        : "border-slate-200 bg-white text-slate-700 hover:bg-slate-100"
    }`;

  const presets: { id: Exclude<PageSizePreset, "custom">; label: string }[] = [
    { id: "a4", label: "A4" },
    { id: "letter", label: "Letter" },
    { id: "legal", label: "Legal" },
  ];

  const directions: { id: TextDirection; label: string }[] = [
    { id: "rtl", label: "RTL (راست‌به‌چپ)" },
    { id: "ltr", label: "LTR" },
    { id: "auto", label: "Auto" },
  ];

  return (
    <div className="flex flex-wrap items-center gap-3">
      {/* Paper Size */}
      <div className="flex items-center gap-1.5 border-r border-slate-200 pr-3">
        <FileText className="h-3.5 w-3.5 text-slate-500" />
        <span className="text-[11px] font-medium text-slate-500">Size:</span>
        {presets.map((preset) => (
          <button
            key={preset.id}
            type="button"
            onClick={() => setPagePreset(preset.id)}
            className={buttonClass(pageSetup.preset === preset.id)}
          >
            {preset.label}
          </button>
        ))}
      </div>

      {/* Orientation */}
      <div className="flex items-center gap-1.5 border-r border-slate-200 pr-3">
        <span className="text-[11px] font-medium text-slate-500">
          Orientation:
        </span>
        <button
          type="button"
          onClick={() => setPageOrientation("portrait")}
          className={buttonClass(pageSetup.orientation === "portrait")}
        >
          <RectangleVertical className="h-3.5 w-3.5" />
          <span>Portrait</span>
        </button>
        <button
          type="button"
          onClick={() => setPageOrientation("landscape")}
          className={buttonClass(pageSetup.orientation === "landscape")}
        >
          <RectangleHorizontal className="h-3.5 w-3.5" />
          <span>Landscape</span>
        </button>
      </div>

      {/* Margins */}
      <div className="flex items-center gap-1.5 border-r border-slate-200 pr-3">
        <span className="text-[11px] font-medium text-slate-500">Margins:</span>
        {MARGIN_PRESETS.map((preset) => (
          <button
            key={preset.id}
            type="button"
            onClick={() => setPageMargins(preset.margins)}
            className={buttonClass(marginsMatch(pageSetup.margins, preset.margins))}
          >
            {preset.label}
          </button>
        ))}
      </div>

      {/* Section Default Direction */}
      <div className="flex items-center gap-1.5 border-r border-slate-200 pr-3">
        <span className="text-[11px] font-medium text-slate-500">
          Section Direction:
        </span>
        {directions.map((dir) => (
          <button
            key={dir.id}
            type="button"
            onClick={() => setDefaultDirection(dir.id)}
            className={buttonClass(pageSetup.defaultDirection === dir.id)}
          >
            {dir.label}
          </button>
        ))}
      </div>

      {/* Header & Footer */}
      <div
        className="flex flex-wrap items-center gap-1.5"
        aria-label="Header and Footer"
      >
        <span className="text-[11px] font-medium text-slate-500">
          Header &amp; Footer:
        </span>
        <input
          type="text"
          aria-label="Header Text"
          placeholder="Header text..."
          value={pageSetup.headerText ?? ""}
          onChange={(e) =>
            updatePageSetup({
              headerText:
                e.target.value.length > 0 ? e.target.value : undefined,
            })
          }
          className="h-7 w-32 rounded border border-slate-200 bg-white px-2 text-xs text-slate-700 placeholder:text-slate-400 focus:border-blue-400 focus:outline-none"
        />
        <input
          type="text"
          aria-label="Footer Text"
          placeholder="Footer text..."
          value={pageSetup.footerText ?? ""}
          onChange={(e) =>
            updatePageSetup({
              footerText:
                e.target.value.length > 0 ? e.target.value : undefined,
            })
          }
          className="h-7 w-32 rounded border border-slate-200 bg-white px-2 text-xs text-slate-700 placeholder:text-slate-400 focus:border-blue-400 focus:outline-none"
        />
        <button
          type="button"
          aria-label="Toggle Page Numbers"
          aria-pressed={Boolean(pageSetup.showPageNumbers)}
          onClick={() =>
            updatePageSetup({
              showPageNumbers: pageSetup.showPageNumbers ? undefined : true,
            })
          }
          className={buttonClass(Boolean(pageSetup.showPageNumbers))}
        >
          <Hash className="h-3.5 w-3.5" />
          <span>Page Numbers</span>
        </button>
        {pageSetup.showPageNumbers && (
          <select
            aria-label="Page Number Format"
            value={
              pageSetup.pageNumberFormat ??
              (pageSetup.defaultDirection === "rtl" ? "persian" : "decimal")
            }
            onChange={(e) =>
              updatePageSetup({
                pageNumberFormat: e.target.value as PageNumberFormat,
              })
            }
            className="h-7 rounded border border-slate-200 bg-white px-2 text-xs text-slate-700 focus:border-blue-400 focus:outline-none"
          >
            <option value="decimal">1, 2, 3</option>
            <option value="persian">۱، ۲، ۳</option>
          </select>
        )}
      </div>
    </div>
  );
}
