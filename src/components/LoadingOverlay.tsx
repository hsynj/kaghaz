import { FileText, Loader2 } from "lucide-react";
import type { LoadProgressStage } from "../types/ipc";

export interface LoadingOverlayProps {
  fileName: string;
  stage: LoadProgressStage;
  percent: number;
  detail?: string;
}

const STAGE_LABELS: Record<LoadProgressStage, string> = {
  reading_archive: "Reading Archive",
  parsing_xml: "Parsing Document XML",
  validating: "Validating Document",
  rendering: "Rendering Pages",
};

export function LoadingOverlay({
  fileName,
  stage,
  percent,
  detail,
}: LoadingOverlayProps) {
  const clampedPercent = Math.max(0, Math.min(100, Math.round(percent)));
  const stageLabel = STAGE_LABELS[stage] ?? "Loading";

  return (
    <div
      className="kaghaz-no-print fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 backdrop-blur-[2px]"
      role="dialog"
      aria-modal="true"
      aria-labelledby="kaghaz-loading-title"
      aria-live="polite"
      data-testid="kaghaz-loading-overlay"
      data-stage={stage}
    >
      <div className="w-full max-w-md rounded-xl border border-slate-200 bg-white p-5 shadow-xl">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-blue-50 text-blue-600">
            <FileText className="h-5 w-5" />
          </div>
          <div className="min-w-0 flex-1">
            <h2
              id="kaghaz-loading-title"
              className="truncate text-sm font-semibold text-slate-900"
            >
              {fileName}
            </h2>
            <p className="mt-0.5 flex items-center gap-1.5 text-xs font-medium text-blue-700">
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
              <span>{stageLabel}</span>
            </p>
          </div>
          <span
            className="text-sm font-semibold tabular-nums text-slate-700"
            data-testid="kaghaz-loading-percent"
          >
            {clampedPercent}%
          </span>
        </div>

        <div
          className="mt-4 h-2.5 w-full overflow-hidden rounded-full bg-slate-100"
          role="progressbar"
          aria-valuenow={clampedPercent}
          aria-valuemin={0}
          aria-valuemax={100}
        >
          <div
            className="h-full rounded-full bg-blue-600 transition-[width] duration-150 ease-out"
            style={{ width: `${clampedPercent}%` }}
          />
        </div>

        {detail && (
          <p
            className="mt-2.5 truncate text-xs text-slate-500"
            data-testid="kaghaz-loading-detail"
          >
            {detail}
          </p>
        )}
      </div>
    </div>
  );
}

export default LoadingOverlay;
