import { X } from "lucide-react";
import type { RecoveryMeta } from "../../types/ipc";

export interface RecoveryModalProps {
  isOpen: boolean;
  snapshots: RecoveryMeta[];
  contextMessage?: string | null;
  busySnapshotId?: string | null;
  onRestore: (id: string) => void;
  onDiscard: (id: string) => void;
  onClose?: () => void;
}

export function RecoveryModal({
  isOpen,
  snapshots,
  contextMessage,
  busySnapshotId,
  onRestore,
  onDiscard,
  onClose,
}: RecoveryModalProps) {
  if (!isOpen || snapshots.length === 0) {
    return null;
  }

  const defaultDescription =
    "Kaghaz found unsaved recovery snapshot(s) from a previous session. Choose whether to restore or discard each document.";

  return (
    <div
      className="kaghaz-no-print fixed inset-0 z-50 flex items-center justify-center bg-slate-900/55 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
      aria-labelledby="recovery-modal-title"
      data-testid="recovery-modal"
    >
      <div className="flex max-h-[85vh] w-full max-w-2xl flex-col rounded-2xl border border-slate-200 bg-white shadow-2xl">
        {/* Header */}
        <div className="flex items-start justify-between border-b border-slate-100 p-6 pb-4">
          <div>
            <h2
              id="recovery-modal-title"
              className="text-xl font-bold tracking-tight text-slate-900"
            >
              Document Recovery
            </h2>
            <p className="mt-1 text-sm text-slate-600">
              {contextMessage ?? defaultDescription}
            </p>
          </div>
          {onClose && (
            <button
              type="button"
              onClick={onClose}
              data-testid="recovery-close-btn"
              className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600"
              title="Close"
            >
              <X className="h-5 w-5" />
            </button>
          )}
        </div>

        {/* List of Snapshots */}
        <div className="flex-1 overflow-y-auto p-6 space-y-4">
          {snapshots.map((meta) => {
            const isBusy = busySnapshotId === meta.id;
            const formattedDate = new Date(
              meta.updatedAt < 1e12 ? meta.updatedAt * 1000 : meta.updatedAt,
            ).toLocaleString();

            return (
              <div
                key={meta.id}
                data-testid={`recovery-item-${meta.id}`}
                className="flex flex-col gap-3 rounded-xl border border-slate-200 bg-slate-50/60 p-4 sm:flex-row sm:items-center sm:justify-between"
              >
                <div className="min-w-0 flex-1">
                  <h3 className="truncate font-semibold text-slate-900">
                    {meta.title}
                  </h3>
                  <p className="truncate text-xs font-medium text-slate-500">
                    {meta.originalPath ?? "Unsaved document (Untitled)"}
                  </p>
                  <p className="mt-1 text-[11px] text-slate-400">
                    Last updated: {formattedDate}
                  </p>
                </div>

                <div className="flex items-center gap-2 pt-2 sm:pt-0">
                  <button
                    type="button"
                    disabled={busySnapshotId != null}
                    onClick={() => onDiscard(meta.id)}
                    data-testid={`recovery-discard-${meta.id}`}
                    className="rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-50"
                  >
                    {isBusy ? "Processing..." : "Discard"}
                  </button>
                  <button
                    type="button"
                    disabled={busySnapshotId != null}
                    onClick={() => onRestore(meta.id)}
                    data-testid={`recovery-restore-${meta.id}`}
                    className="rounded-lg bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
                  >
                    {isBusy ? "Restoring..." : "Restore"}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

export default RecoveryModal;
