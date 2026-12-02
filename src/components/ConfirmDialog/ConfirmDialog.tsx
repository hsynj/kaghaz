import { useEffect } from "react";

export interface ConfirmDialogProps {
  isOpen: boolean;
  fileName: string;
  isSaving?: boolean;
  onSave: () => void;
  onDontSave: () => void;
  onCancel: () => void;
}

export function ConfirmDialog({
  isOpen,
  fileName,
  isSaving = false,
  onSave,
  onDontSave,
  onCancel,
}: ConfirmDialogProps) {
  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isSaving) {
        e.preventDefault();
        onCancel();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [isOpen, isSaving, onCancel]);

  if (!isOpen) {
    return null;
  }

  return (
    <div
      className="kaghaz-no-print fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 backdrop-blur-[2px]"
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-dialog-title"
      data-testid="unsaved-confirm-dialog"
    >
      <div className="w-full max-w-md rounded-xl border border-slate-200 bg-white p-6 shadow-2xl">
        <h2
          id="confirm-dialog-title"
          className="text-lg font-semibold text-slate-900"
        >
          Save changes to "{fileName}"?
        </h2>
        <p className="mt-2 text-sm text-slate-600">
          Your changes will be lost if you don't save them.
        </p>

        <div className="mt-6 flex items-center justify-end gap-3">
          <button
            type="button"
            disabled={isSaving}
            onClick={onCancel}
            data-testid="confirm-cancel-btn"
            className="rounded-lg px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-50"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={isSaving}
            onClick={onDontSave}
            data-testid="confirm-dont-save-btn"
            className="rounded-lg bg-rose-50 px-4 py-2 text-sm font-medium text-rose-700 hover:bg-rose-100 disabled:opacity-50"
          >
            Don't Save
          </button>
          <button
            type="button"
            disabled={isSaving}
            onClick={onSave}
            data-testid="confirm-save-btn"
            className="rounded-lg bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700 disabled:opacity-50"
          >
            {isSaving ? "Saving..." : "Save"}
          </button>
        </div>
      </div>
    </div>
  );
}

export default ConfirmDialog;
