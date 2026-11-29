import type { Editor, JSONContent } from "@tiptap/react";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { astToTipTap } from "./bridge/astToTipTap";
import { tipTapToAst } from "./bridge/tipTapToAst";
import { LoadingOverlay } from "./components/LoadingOverlay";
import { RibbonToolbar } from "./components/Ribbon/RibbonToolbar";
import { SearchBar } from "./components/SearchBar/SearchBar";
import { StatusBar } from "./components/StatusBar/StatusBar";
import { DocumentHeader } from "./components/TitleBar/DocumentHeader";
import { KaghazEditor } from "./editor/KaghazEditor";
import type { PaginationProgressPayload } from "./editor/extensions";
import {
  newDocument,
  normalizeAppError,
  openDocx,
  saveDocx,
  subscribeLoadProgress,
} from "./services/tauriClient";
import { DEFAULT_FILE_NAME, useDocumentStore } from "./store/documentStore";
import "./styles/globals.css";
import type {
  KaghazDocument,
  PageSizePreset,
  TextDirection,
} from "./types/ast";
import type {
  AppErrorPayload,
  DocumentSession,
  LoadProgressStage,
} from "./types/ipc";
import {
  ZOOM_CONFIG,
  type DocumentStats,
  type ToastMessage,
  type ToastSeverity,
} from "./types/ui";

interface ActiveLoadProgress {
  fileName: string;
  stage: LoadProgressStage;
  percent: number;
  detail?: string;
}

export function App() {
  const [editor, setEditor] = useState<Editor | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const [sessionVersion, setSessionVersion] = useState(0);
  const [sessionContent, setSessionContent] = useState<JSONContent>(() =>
    astToTipTap(useDocumentStore.getState().document),
  );
  const [stats, setStats] = useState<DocumentStats>({
    wordCount: 0,
    characterCount: 0,
    characterCountNoSpaces: 0,
  });
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [loadProgress, setLoadProgress] = useState<ActiveLoadProgress | null>(
    null,
  );
  const [searchState, setSearchState] = useState<{
    isOpen: boolean;
    showReplace: boolean;
    seedQuery: string;
    focusToken: number;
  }>({
    isOpen: false,
    showReplace: false,
    seedQuery: "",
    focusToken: 0,
  });
  const awaitingOpenRef = useRef(false);
  const awaitingRenderRef = useRef(false);

  const fileName = useDocumentStore((state) => state.fileName);
  const isDirty = useDocumentStore((state) => state.isDirty);
  const setDocumentSession = useDocumentStore(
    (state) => state.setDocumentSession,
  );

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const pushToast = useCallback(
    (
      severity: ToastSeverity,
      title: string,
      message: string,
      options?: { details?: string; errorCode?: AppErrorPayload["code"]; durationMs?: number },
    ) => {
      const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
      const durationMs = options?.durationMs ?? (severity === "error" ? 7000 : 3500);
      setToasts((prev) => [
        ...prev,
        {
          id,
          severity,
          title,
          message,
          details: options?.details,
          errorCode: options?.errorCode,
          durationMs,
        },
      ]);
      window.setTimeout(() => {
        dismissToast(id);
      }, durationMs);
    },
    [dismissToast],
  );

  const pushErrorToast = useCallback(
    (title: string, error: unknown) => {
      const payload = normalizeAppError(error);
      pushToast("error", title, payload.message, {
        details: payload.details,
        errorCode: payload.code,
        durationMs: 8000,
      });
    },
    [pushToast],
  );

  const applySession = useCallback(
    (session: DocumentSession) => {
      setDocumentSession(session);
      setSessionContent(astToTipTap(session.document));
      setSessionVersion((v) => v + 1);
    },
    [setDocumentSession],
  );

  const getCurrentAstDocument = useCallback((): KaghazDocument => {
    const baseDoc = useDocumentStore.getState().document;
    if (!editor) {
      return baseDoc;
    }
    return tipTapToAst(editor.getJSON(), baseDoc);
  }, [editor]);

  const handleNewDocument = useCallback(
    async (
      preset: PageSizePreset = "a4",
      defaultDirection: TextDirection = "auto",
    ) => {
      if (isBusy) return;
      setIsBusy(true);
      try {
        const session = await newDocument(preset, defaultDirection);
        applySession(session);
      } catch (error) {
        pushErrorToast("Failed to create document", error);
      } finally {
        setIsBusy(false);
      }
    },
    [applySession, isBusy, pushErrorToast],
  );

  const handleOpenDocument = useCallback(async () => {
    if (isBusy) return;
    setIsBusy(true);
    try {
      const session = await openDocx(undefined, {
        onFileSelected: (selectedFileName) => {
          awaitingOpenRef.current = true;
          awaitingRenderRef.current = false;
          setLoadProgress({
            fileName: selectedFileName || DEFAULT_FILE_NAME,
            stage: "reading_archive",
            percent: 2,
            detail: "Opening .docx archive...",
          });
        },
      });
      awaitingOpenRef.current = false;

      if (!session) {
        awaitingRenderRef.current = false;
        setLoadProgress(null);
        return;
      }

      setLoadProgress({
        fileName: session.fileName,
        stage: "rendering",
        percent: 88,
        detail: "Preparing pages in editor...",
      });

      // Yield a paint frame so the "Rendering Pages" progress bar paints beforeTipTap mounts
      await new Promise<void>((resolve) => {
        if (typeof requestAnimationFrame === "function") {
          requestAnimationFrame(() => resolve());
        } else {
          setTimeout(resolve, 0);
        }
      });

      awaitingRenderRef.current = true;
      applySession(session);
      pushToast("info", "Document opened", session.fileName);
    } catch (error) {
      awaitingOpenRef.current = false;
      awaitingRenderRef.current = false;
      setLoadProgress(null);
      pushErrorToast("Could not open .docx file", error);
    } finally {
      setIsBusy(false);
    }
  }, [applySession, isBusy, pushErrorToast, pushToast]);

  const handlePaginationProgress = useCallback(
    (progress: PaginationProgressPayload) => {
      if (!awaitingRenderRef.current) {
        return;
      }
      if (progress.done) {
        awaitingRenderRef.current = false;
        setLoadProgress(null);
        return;
      }
      const ratio = progress.scannedBlocks / Math.max(1, progress.totalBlocks);
      const pct = Math.min(99, 88 + Math.round(ratio * 11));
      setLoadProgress((prev) =>
        prev
          ? {
              ...prev,
              stage: "rendering",
              percent: Math.max(prev.percent, pct),
              detail: `Paginating layout (${progress.currentPage} pages)...`,
            }
          : null,
      );
    },
    [],
  );

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | null = null;

    void subscribeLoadProgress((payload) => {
      if (cancelled || !awaitingOpenRef.current) {
        return;
      }
      setLoadProgress((prev) => ({
        fileName: prev?.fileName ?? DEFAULT_FILE_NAME,
        stage: payload.stage,
        percent: Math.max(prev?.percent ?? 0, payload.percent),
        detail: payload.detail ?? prev?.detail,
      }));
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const performSave = useCallback(
    async (forceSaveAs: boolean) => {
      if (isBusy) return;
      setIsBusy(true);
      try {
        const state = useDocumentStore.getState();
        const nextAst = getCurrentAstDocument();
        const targetPath = forceSaveAs ? null : state.currentPath;
        const response = await saveDocx(
          {
            filePath: targetPath,
            document: nextAst,
          },
          state.fileName,
        );

        if (response.saved && response.filePath && response.fileName) {
          setDocumentSession({
            filePath: response.filePath,
            fileName: response.fileName,
            document: nextAst,
          });
          pushToast("success", "Document saved", response.fileName);
        }
      } catch (error) {
        pushErrorToast("Failed to save .docx file", error);
      } finally {
        setIsBusy(false);
      }
    },
    [getCurrentAstDocument, isBusy, pushErrorToast, pushToast, setDocumentSession],
  );

  const handleSaveDocument = useCallback(() => {
    void performSave(false);
  }, [performSave]);

  const handleSaveAsDocument = useCallback(() => {
    void performSave(true);
  }, [performSave]);

  const openSearchBar = useCallback(
    (showReplace: boolean) => {
      let selectedText = "";
      if (editor && !editor.isDestroyed) {
        const { from, to } = editor.state.selection;
        if (from !== to) {
          selectedText = editor.state.doc.textBetween(from, to, " ").trim();
        }
      }
      setSearchState((prev) => ({
        isOpen: true,
        showReplace: showReplace ? true : prev.isOpen ? prev.showReplace : false,
        seedQuery: selectedText,
        focusToken: prev.focusToken + 1,
      }));
    },
    [editor],
  );

  const handleToggleReplace = useCallback(() => {
    setSearchState((prev) => ({
      ...prev,
      showReplace: !prev.showReplace,
    }));
  }, []);

  const handleCloseSearch = useCallback(() => {
    setSearchState((prev) => ({
      ...prev,
      isOpen: false,
      seedQuery: "",
    }));
  }, []);

  useEffect(() => {
    document.title = `${isDirty ? "* " : ""}${fileName} — Kaghaz`;
  }, [fileName, isDirty]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.isComposing) return;
      const mod = event.ctrlKey || event.metaKey;
      if (!mod || event.altKey) return;

      const { code, shiftKey } = event;

      if (!shiftKey && code === "KeyN") {
        event.preventDefault();
        event.stopPropagation();
        void handleNewDocument("a4", "auto");
      } else if (!shiftKey && code === "KeyO") {
        event.preventDefault();
        event.stopPropagation();
        void handleOpenDocument();
      } else if (shiftKey && code === "KeyS") {
        event.preventDefault();
        event.stopPropagation();
        void performSave(true);
      } else if (!shiftKey && code === "KeyS") {
        event.preventDefault();
        event.stopPropagation();
        void performSave(false);
      } else if (!shiftKey && code === "KeyF") {
        event.preventDefault();
        event.stopPropagation();
        openSearchBar(false);
      } else if (!shiftKey && code === "KeyH") {
        event.preventDefault();
        event.stopPropagation();
        openSearchBar(true);
      } else if (!shiftKey && code === "KeyP") {
        event.preventDefault();
        event.stopPropagation();
        window.print();
      } else if (code === "Equal" || code === "NumpadAdd") {
        event.preventDefault();
        event.stopPropagation();
        const { zoomPercent, setZoomPercent } = useDocumentStore.getState();
        setZoomPercent(zoomPercent + ZOOM_CONFIG.step);
      } else if (!shiftKey && (code === "Minus" || code === "NumpadSubtract")) {
        event.preventDefault();
        event.stopPropagation();
        const { zoomPercent, setZoomPercent } = useDocumentStore.getState();
        setZoomPercent(zoomPercent - ZOOM_CONFIG.step);
      } else if (!shiftKey && (code === "Digit0" || code === "Numpad0")) {
        event.preventDefault();
        event.stopPropagation();
        useDocumentStore.getState().setZoomPercent(ZOOM_CONFIG.defaultPercent);
      }
    };

    window.addEventListener("keydown", handleKeyDown, { capture: true });
    return () => {
      window.removeEventListener("keydown", handleKeyDown, { capture: true });
    };
  }, [handleNewDocument, handleOpenDocument, openSearchBar, performSave]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-slate-200 text-slate-900">
      <DocumentHeader
        editor={editor}
        isBusy={isBusy}
        onNew={handleNewDocument}
        onOpen={handleOpenDocument}
        onSave={handleSaveDocument}
        onSaveAs={handleSaveAsDocument}
      />

      <RibbonToolbar editor={editor} />

      <main className="relative flex min-h-0 flex-1 flex-col overflow-hidden">
        <SearchBar
          editor={editor}
          isOpen={searchState.isOpen}
          showReplace={searchState.showReplace}
          seedQuery={searchState.seedQuery}
          focusToken={searchState.focusToken}
          onToggleReplace={handleToggleReplace}
          onClose={handleCloseSearch}
        />
        <KaghazEditor
          content={sessionContent}
          sessionVersion={sessionVersion}
          onEditorReady={setEditor}
          onStatsChange={setStats}
          onPaginationProgress={handlePaginationProgress}
        />
      </main>

      <StatusBar stats={stats} />

      {loadProgress && (
        <LoadingOverlay
          fileName={loadProgress.fileName}
          stage={loadProgress.stage}
          percent={loadProgress.percent}
          detail={loadProgress.detail}
        />
      )}

      {toasts.length > 0 && (
        <div
          className="kaghaz-no-print fixed right-4 bottom-10 z-50 flex max-w-md flex-col gap-2"
          role="status"
          aria-live="polite"
          data-testid="toast-container"
        >
          {toasts.map((toast) => {
            const borderClass =
              toast.severity === "error"
                ? "border-rose-300 bg-rose-50/95"
                : toast.severity === "success"
                  ? "border-emerald-200 bg-white"
                  : "border-slate-200 bg-white";

            return (
              <div
                key={toast.id}
                className={`flex items-start gap-2.5 rounded-lg border p-3 shadow-lg ${borderClass}`}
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
                    <span className="font-semibold text-slate-900">{toast.title}</span>
                    {toast.errorCode && (
                      <span className="rounded bg-rose-100 px-1.5 py-0.5 font-mono text-[10px] font-medium text-rose-700">
                        {toast.errorCode}
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 break-words text-slate-700">{toast.message}</div>
                  {toast.details && (
                    <div className="mt-1 break-words font-mono text-[11px] text-slate-500">
                      {toast.details}
                    </div>
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => dismissToast(toast.id)}
                  className="rounded p-0.5 text-slate-400 hover:bg-slate-200/60 hover:text-slate-600"
                  aria-label="Dismiss notification"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

export default App;
