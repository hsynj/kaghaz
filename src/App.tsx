import type { Editor, JSONContent } from "@tiptap/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { astToTipTap } from "./bridge/astToTipTap";
import { tipTapToAst } from "./bridge/tipTapToAst";
import { ConfirmDialog } from "./components/ConfirmDialog/ConfirmDialog";
import { LoadingOverlay } from "./components/LoadingOverlay";
import { RecoveryModal } from "./components/RecoveryModal/RecoveryModal";
import { RibbonToolbar } from "./components/Ribbon/RibbonToolbar";
import { SearchBar } from "./components/SearchBar/SearchBar";
import { StatusBar } from "./components/StatusBar/StatusBar";
import {
  AUTO_SAVE_STORAGE_KEY,
  DocumentHeader,
} from "./components/TitleBar/DocumentHeader";
import { Toast } from "./components/Toast/Toast";
import { KaghazEditor } from "./editor/KaghazEditor";
import type { PaginationProgressPayload } from "./editor/extensions";
import {
  addRecentFile,
  clearRecentFiles,
  getRecentFiles,
  type RecentFileEntry,
} from "./services/recentFiles";
import {
  deleteRecoverySnapshot,
  destroyCurrentWindow,
  exportPdf,
  listRecoverySnapshots,
  loadRecoverySnapshot,
  newDocument,
  normalizeAppError,
  openDocx,
  pickSavePdfPath,
  saveDocx,
  saveRecoverySnapshot,
  subscribeLoadProgress,
  subscribeWindowCloseRequested,
  takePendingOpenPath,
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
  RecoveryMeta,
} from "./types/ipc";
import {
  ZOOM_CONFIG,
  type DocumentStats,
  type ToastMessage,
  type ToastSeverity,
} from "./types/ui";

export const AUTO_SAVE_DEBOUNCE_MS = 30_000;
export const RECOVERY_SNAPSHOT_DEBOUNCE_MS = 15_000;

function generateSnapshotId(): string {
  return `doc-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

interface ActiveLoadProgress {
  fileName: string;
  stage: LoadProgressStage;
  percent: number;
  detail?: string;
}

type PendingUnsavedAction =
  | { kind: "new"; preset: PageSizePreset; defaultDirection: TextDirection }
  | { kind: "open"; filePath?: string }
  | { kind: "close" };

export function App() {
  const [editor, setEditor] = useState<Editor | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const [sessionVersion, setSessionVersion] = useState(0);
  const [editRevision, setEditRevision] = useState(0);
  const editRevisionRef = useRef(0);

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

  const [saveStatusText, setSaveStatusText] = useState<string | null>(null);
  const [recentFiles, setRecentFiles] = useState<RecentFileEntry[]>(() =>
    getRecentFiles(),
  );
  const [autoSaveEnabled, setAutoSaveEnabled] = useState(() => {
    return localStorage.getItem(AUTO_SAVE_STORAGE_KEY) === "true";
  });
  const [pendingAction, setPendingAction] =
    useState<PendingUnsavedAction | null>(null);
  const [recoverySnapshots, setRecoverySnapshots] = useState<RecoveryMeta[]>(
    [],
  );
  const [recoveryContextMessage, setRecoveryContextMessage] = useState<
    string | null
  >(null);
  const [busySnapshotId, setBusySnapshotId] = useState<string | null>(null);

  const awaitingOpenRef = useRef(false);
  const awaitingRenderRef = useRef(false);
  const sessionIdRef = useRef<string>(generateSnapshotId());
  const autoSavingRef = useRef(false);

  const fileName = useDocumentStore((state) => state.fileName);
  const currentPath = useDocumentStore((state) => state.currentPath);
  const isDirty = useDocumentStore((state) => state.isDirty);
  const docStore = useDocumentStore((state) => state.document);
  const setDocumentSession = useDocumentStore(
    (state) => state.setDocumentSession,
  );
  const setDirty = useDocumentStore((state) => state.setDirty);

  const bumpEditRevision = useCallback(() => {
    editRevisionRef.current += 1;
    setEditRevision(editRevisionRef.current);
    setSaveStatusText(null);
  }, []);

  // Track store-level AST edits (e.g., Ribbon page setup / margins / metadata)
  useEffect(() => {
    if (useDocumentStore.getState().isDirty) {
      bumpEditRevision();
    }
  }, [docStore, bumpEditRevision]);

  const handleEditorContentChange = useCallback(
    (_json: JSONContent) => {
      bumpEditRevision();
    },
    [bumpEditRevision],
  );

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const pushToast = useCallback(
    (
      severity: ToastSeverity,
      title: string,
      message: string,
      options?: {
        details?: string;
        errorCode?: AppErrorPayload["code"];
        durationMs?: number;
      },
    ) => {
      const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
      const durationMs =
        options?.durationMs ?? (severity === "error" ? 6000 : 3000);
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

  const getCurrentAstDocument = useCallback((): KaghazDocument => {
    const baseDoc = useDocumentStore.getState().document;
    if (!editor) {
      return baseDoc;
    }
    return tipTapToAst(editor.getJSON(), baseDoc);
  }, [editor]);

  const applySession = useCallback(
    (session: DocumentSession, newSessionId?: string) => {
      const nextTipTap = astToTipTap(session.document);
      setDocumentSession(session);
      setSessionContent(nextTipTap);
      setSessionVersion((v) => v + 1);
      sessionIdRef.current = newSessionId ?? generateSnapshotId();
      setSaveStatusText(null);
    },
    [setDocumentSession],
  );



  const executeOpenDocument = useCallback(async (initialPath?: string) => {
    setIsBusy(true);
    try {
      const session = await openDocx(initialPath, {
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

      // Yield a paint frame so the "Rendering Pages" progress bar paints before TipTap mounts
      await new Promise<void>((resolve) => {
        if (typeof requestAnimationFrame === "function") {
          requestAnimationFrame(() => resolve());
        } else {
          setTimeout(resolve, 0);
        }
      });

      awaitingRenderRef.current = true;
      applySession(session);
      if (session.filePath) {
        setRecentFiles(addRecentFile(session.filePath, session.fileName));
      }
      pushToast("info", "Document opened", session.fileName);

      if (session.filePath) {
        const snaps = await listRecoverySnapshots().catch(() => []);
        const matching = snaps.filter(
          (m) =>
            m.originalPath === session.filePath &&
            (m.originalModifiedAt == null || m.updatedAt > m.originalModifiedAt),
        );
        if (matching.length > 0) {
          setRecoveryContextMessage(
            `A newer unsaved recovery snapshot was found for "${session.fileName}". Would you like to restore your unsaved changes?`,
          );
          setRecoverySnapshots(matching);
        }
      }
    } catch (error) {
      awaitingOpenRef.current = false;
      awaitingRenderRef.current = false;
      setLoadProgress(null);
      pushErrorToast("Could not open .docx file", error);
    } finally {
      setIsBusy(false);
    }
  }, [applySession, pushErrorToast, pushToast]);

  const startupHandledRef = useRef(false);

  // Open pending CLI / OS-associated .docx on startup, or check global crash-recovery snapshots
  useEffect(() => {
    if (startupHandledRef.current) {
      return;
    }
    startupHandledRef.current = true;

    void (async () => {
      const pendingPath = await takePendingOpenPath().catch(() => null);
      if (pendingPath) {
        await executeOpenDocument(pendingPath);
        return;
      }

      const snaps = await listRecoverySnapshots().catch(() => []);
      if (snaps.length > 0) {
        setRecoveryContextMessage(null);
        setRecoverySnapshots(snaps);
      }
    })();
  }, [executeOpenDocument]);

  // Crash Recovery Background Snapshot (15s debounce, always-on for saved and Untitled docs)
  useEffect(() => {
    if (!isDirty) return;

    const timer = window.setTimeout(() => {
      const state = useDocumentStore.getState();
      if (!state.isDirty) return;
      const currentDoc = getCurrentAstDocument();
      saveRecoverySnapshot(
        sessionIdRef.current,
        state.currentPath,
        state.fileName,
        currentDoc,
      ).catch(() => {});
    }, RECOVERY_SNAPSHOT_DEBOUNCE_MS);

    return () => {
      window.clearTimeout(timer);
    };
  }, [isDirty, editRevision, currentPath, fileName, getCurrentAstDocument]);

  // Auto-Save (30s debounce, non-blocking, only when enabled + has filePath + isDirty)
  useEffect(() => {
    if (!autoSaveEnabled || !isDirty || !currentPath) return;

    const revisionAtStart = editRevisionRef.current;
    const pathAtStart = currentPath;
    const fileNameAtStart = useDocumentStore.getState().fileName;

    const timer = window.setTimeout(() => {
      void (async () => {
        if (autoSavingRef.current) return;
        const currentState = useDocumentStore.getState();
        if (!currentState.isDirty || currentState.currentPath !== pathAtStart) {
          return;
        }

        autoSavingRef.current = true;
        try {
          const doc = getCurrentAstDocument();
          const response = await saveDocx(
            {
              filePath: pathAtStart,
              document: doc,
            },
            fileNameAtStart,
          );

          if (response.saved) {
            await deleteRecoverySnapshot(sessionIdRef.current).catch(() => {});

            if (
              editRevisionRef.current === revisionAtStart &&
              useDocumentStore.getState().currentPath === pathAtStart
            ) {
              setDocumentSession({
                filePath: response.filePath ?? pathAtStart,
                fileName: response.fileName ?? fileNameAtStart,
                document: doc,
              });
              setSaveStatusText("Auto-saved");
            }
          }
        } catch {
          // Keep dirty state intact on background auto-save failure; crash recovery still protects edits.
        } finally {
          autoSavingRef.current = false;
        }
      })();
    }, AUTO_SAVE_DEBOUNCE_MS);

    return () => {
      window.clearTimeout(timer);
    };
  }, [
    autoSaveEnabled,
    isDirty,
    currentPath,
    editRevision,
    getCurrentAstDocument,
    setDocumentSession,
  ]);

  const executeNewDocument = useCallback(
    async (
      preset: PageSizePreset = "a4",
      defaultDirection: TextDirection = "auto",
    ) => {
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
    [applySession, pushErrorToast],
  );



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
    async (forceSaveAs: boolean): Promise<boolean> => {
      if (isBusy) return false;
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

        if (!response.saved || !response.filePath || !response.fileName) {
          return false;
        }

        setDocumentSession({
          filePath: response.filePath,
          fileName: response.fileName,
          document: nextAst,
        });
        setRecentFiles(addRecentFile(response.filePath, response.fileName));
        setSaveStatusText(null);

        await deleteRecoverySnapshot(sessionIdRef.current).catch(() => {});
        const allSnaps = await listRecoverySnapshots().catch(() => []);
        for (const snap of allSnaps) {
          if (snap.originalPath === response.filePath) {
            await deleteRecoverySnapshot(snap.id).catch(() => {});
          }
        }

        pushToast("success", `Saved: ${response.fileName}`, "", {
          durationMs: 3000,
        });
        return true;
      } catch (error) {
        pushErrorToast("Failed to save .docx file", error);
        return false;
      } finally {
        setIsBusy(false);
      }
    },
    [getCurrentAstDocument, isBusy, pushErrorToast, pushToast, setDocumentSession],
  );

  const runUnsavedAction = useCallback(
    async (action: PendingUnsavedAction) => {
      if (action.kind === "new") {
        await executeNewDocument(action.preset, action.defaultDirection);
      } else if (action.kind === "open") {
        await executeOpenDocument(action.filePath);
      } else {
        await destroyCurrentWindow();
      }
    },
    [executeNewDocument, executeOpenDocument],
  );

  const handleConfirmSave = useCallback(async () => {
    const action = pendingAction;
    if (!action) return;
    const saved = await performSave(false);
    setPendingAction(null);
    if (saved) {
      await runUnsavedAction(action);
    }
  }, [pendingAction, performSave, runUnsavedAction]);

  const handleConfirmDontSave = useCallback(async () => {
    const action = pendingAction;
    setPendingAction(null);
    if (!action) return;
    await deleteRecoverySnapshot(sessionIdRef.current).catch(() => {});
    await runUnsavedAction(action);
  }, [pendingAction, runUnsavedAction]);

  const handleConfirmCancel = useCallback(() => {
    setPendingAction(null);
  }, []);

  const handleNewDocument = useCallback(
    (
      preset: PageSizePreset = "a4",
      defaultDirection: TextDirection = "auto",
    ) => {
      if (isBusy) return;
      if (useDocumentStore.getState().isDirty) {
        setPendingAction({ kind: "new", preset, defaultDirection });
        return;
      }
      void executeNewDocument(preset, defaultDirection);
    },
    [executeNewDocument, isBusy],
  );

  const handleOpenDocument = useCallback(() => {
    if (isBusy) return;
    if (useDocumentStore.getState().isDirty) {
      setPendingAction({ kind: "open" });
      return;
    }
    void executeOpenDocument();
  }, [executeOpenDocument, isBusy]);

  const handleOpenRecentFile = useCallback(
    (filePath: string) => {
      if (isBusy) return;
      if (useDocumentStore.getState().isDirty) {
        setPendingAction({ kind: "open", filePath });
        return;
      }
      void executeOpenDocument(filePath);
    },
    [executeOpenDocument, isBusy],
  );

  const handleClearRecentFiles = useCallback(() => {
    setRecentFiles(clearRecentFiles());
  }, []);

  const handleSaveDocument = useCallback(() => {
    void performSave(false);
  }, [performSave]);

  const handleSaveAsDocument = useCallback(() => {
    void performSave(true);
  }, [performSave]);

  // Intercept native window close when there are unsaved changes
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | null = null;

    void subscribeWindowCloseRequested((event) => {
      if (useDocumentStore.getState().isDirty) {
        event.preventDefault();
        setPendingAction({ kind: "close" });
      }
    })
      .then((fn) => {
        if (cancelled) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  // Browser preview fallback for beforeunload
  useEffect(() => {
    const handleBeforeUnload = (event: BeforeUnloadEvent) => {
      if (useDocumentStore.getState().isDirty) {
        event.preventDefault();
        event.returnValue = "";
      }
    };
    window.addEventListener("beforeunload", handleBeforeUnload);
    return () => {
      window.removeEventListener("beforeunload", handleBeforeUnload);
    };
  }, []);

  const handleRestoreSnapshot = useCallback(
    async (id: string) => {
      setBusySnapshotId(id);
      try {
        const snap = await loadRecoverySnapshot(id);
        applySession(
          {
            filePath: snap.originalPath ?? null,
            fileName: snap.title || DEFAULT_FILE_NAME,
            document: snap.document,
          },
          snap.id,
        );
        setDirty(true);
        setRecoverySnapshots([]);
        setRecoveryContextMessage(null);
        pushToast(
          "info",
          "Document recovered",
          snap.title || DEFAULT_FILE_NAME,
        );
      } catch (error) {
        pushErrorToast("Failed to restore recovery snapshot", error);
      } finally {
        setBusySnapshotId(null);
      }
    },
    [applySession, pushErrorToast, pushToast, setDirty],
  );

  const handleDiscardSnapshot = useCallback(
    async (id: string) => {
      setBusySnapshotId(id);
      try {
        await deleteRecoverySnapshot(id);
        setRecoverySnapshots((prev) => {
          const next = prev.filter((item) => item.id !== id);
          if (next.length === 0) {
            setRecoveryContextMessage(null);
          }
          return next;
        });
      } catch (error) {
        pushErrorToast("Failed to discard recovery snapshot", error);
      } finally {
        setBusySnapshotId(null);
      }
    },
    [pushErrorToast],
  );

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
        showReplace: showReplace
          ? true
          : prev.isOpen
            ? prev.showReplace
            : false,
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

  const handleExportPdf = useCallback(async () => {
    if (isBusy) return;
    setIsBusy(true);
    try {
      const outputPath = await pickSavePdfPath(
        useDocumentStore.getState().fileName,
      );
      if (!outputPath) {
        return;
      }

      const doc = getCurrentAstDocument();
      const writtenPath = await exportPdf(doc, outputPath);
      const exportedName =
        writtenPath.split(/[\\/]/).pop() ||
        outputPath.split(/[\\/]/).pop() ||
        "document.pdf";
      pushToast("success", `PDF exported: ${exportedName}`, "", {
        durationMs: 3000,
      });
    } catch (error) {
      pushErrorToast("PDF export failed", error);
    } finally {
      setIsBusy(false);
    }
  }, [getCurrentAstDocument, isBusy, pushErrorToast, pushToast]);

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
        handleNewDocument("a4", "auto");
      } else if (!shiftKey && code === "KeyO") {
        event.preventDefault();
        event.stopPropagation();
        handleOpenDocument();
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
        void handleExportPdf();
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
  }, [
    handleExportPdf,
    handleNewDocument,
    handleOpenDocument,
    openSearchBar,
    performSave,
  ]);

  return (
    <div className="kaghaz-app kaghaz-app-shell flex h-screen w-screen flex-col overflow-hidden bg-slate-200 text-slate-900">
      <DocumentHeader
        editor={editor}
        isBusy={isBusy}
        autoSaveEnabled={autoSaveEnabled}
        onToggleAutoSave={(enabled) => {
          setAutoSaveEnabled(enabled);
          localStorage.setItem(AUTO_SAVE_STORAGE_KEY, String(enabled));
        }}
        saveStatusText={saveStatusText}
        onNew={handleNewDocument}
        onOpen={handleOpenDocument}
        recentFiles={recentFiles}
        onOpenRecent={handleOpenRecentFile}
        onClearRecent={handleClearRecentFiles}
        onSave={handleSaveDocument}
        onSaveAs={handleSaveAsDocument}
        onExportPdf={handleExportPdf}
      />

      <RibbonToolbar editor={editor} />

      <main className="kaghaz-workspace kaghaz-app-main relative flex min-h-0 flex-1 flex-col overflow-hidden">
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
          onContentChange={handleEditorContentChange}
          onStatsChange={setStats}
          onPaginationProgress={handlePaginationProgress}
        />
      </main>

      <StatusBar stats={stats} />

      <ConfirmDialog
        isOpen={pendingAction !== null}
        fileName={fileName}
        isSaving={isBusy}
        onSave={() => void handleConfirmSave()}
        onDontSave={() => void handleConfirmDontSave()}
        onCancel={handleConfirmCancel}
      />

      <RecoveryModal
        isOpen={recoverySnapshots.length > 0}
        snapshots={recoverySnapshots}
        contextMessage={recoveryContextMessage}
        busySnapshotId={busySnapshotId}
        onRestore={(id) => void handleRestoreSnapshot(id)}
        onDiscard={(id) => void handleDiscardSnapshot(id)}
        onClose={() => {
          setRecoverySnapshots([]);
          setRecoveryContextMessage(null);
        }}
      />

      {loadProgress && (
        <LoadingOverlay
          fileName={loadProgress.fileName}
          stage={loadProgress.stage}
          percent={loadProgress.percent}
          detail={loadProgress.detail}
        />
      )}

      <Toast toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
}

export default App;
