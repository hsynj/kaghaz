import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import type { ToastMessage } from "../../types/ui";

export interface ToastProps {
  toasts: ToastMessage[];
  onDismiss: (id: string) => void;
}

export function Toast({ toasts, onDismiss }: ToastProps) {
  if (toasts.length === 0) {
    return null;
  }

  return (
    <div
      className="kaghaz-no-print fixed bottom-10 left-1/2 z-50 flex w-full max-w-md -translate-x-1/2 flex-col items-center gap-2 px-4 pointer-events-none"
      role="status"
      aria-live="polite"
      data-testid="toast-container"
    >
      {toasts.map((toast) => {
        const variantClass =
          toast.severity === "error"
            ? "border-rose-300 bg-rose-50/95 text-rose-950"
            : toast.severity === "success"
              ? "border-emerald-300 bg-emerald-50/95 text-emerald-950"
              : "border-slate-200 bg-white/95 text-slate-900";

        return (
          <div
            key={toast.id}
            className={`pointer-events-auto flex w-full items-start gap-2.5 rounded-lg border px-3.5 py-2.5 shadow-lg backdrop-blur-xs ${variantClass}`}
            data-testid={`toast-${toast.severity}`}
          >
            <span className="mt-0.5 shrink-0">
              {toast.severity === "error" ? (
                <AlertCircle className="h-4 w-4 text-rose-600" />
              ) : toast.severity === "success" ? (
                <CheckCircle2 className="h-4 w-4 text-emerald-600" />
              ) : (
                <Info className="h-4 w-4 text-blue-600" />
              )}
            </span>
            <div className="min-w-0 flex-1 text-xs">
              <div className="flex items-center gap-2">
                <span className="font-semibold">{toast.title}</span>
                {toast.errorCode && (
                  <span className="rounded bg-rose-100 px-1.5 py-0.5 font-mono text-[10px] font-medium text-rose-700">
                    {toast.errorCode}
                  </span>
                )}
              </div>
              {toast.message && (
                <div className="mt-0.5 break-words opacity-85">{toast.message}</div>
              )}
              {toast.details && (
                <div className="mt-1 break-words font-mono text-[11px] opacity-70">
                  {toast.details}
                </div>
              )}
            </div>
            <button
              type="button"
              onClick={() => onDismiss(toast.id)}
              className="rounded p-0.5 opacity-60 hover:bg-black/5 hover:opacity-100"
              aria-label="Dismiss notification"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}

export default Toast;
