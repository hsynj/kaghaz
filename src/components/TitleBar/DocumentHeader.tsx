import type { Editor } from "@tiptap/react";
import {
  ChevronDown,
  Clock,
  FileDown,
  FilePlus2,
  FolderOpen,
  Redo2,
  Save,
  SaveAll,
  Trash2,
  Undo2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import {
  getParentFolder,
  type RecentFileEntry,
} from "../../services/recentFiles";
import { useDocumentStore } from "../../store/documentStore";
import type { PageSizePreset, TextDirection } from "../../types/ast";

export const AUTO_SAVE_STORAGE_KEY = "kaghaz:auto-save-enabled";

export interface DocumentHeaderProps {
  editor: Editor | null;
  isBusy?: boolean;
  autoSaveEnabled?: boolean;
  onToggleAutoSave?: (enabled: boolean) => void;
  saveStatusText?: string | null;
  onNew?: (preset?: PageSizePreset, defaultDirection?: TextDirection) => void;
  onOpen?: () => void;
  recentFiles?: RecentFileEntry[];
  onOpenRecent?: (filePath: string) => void;
  onClearRecent?: () => void;
  onSave?: () => void;
  onSaveAs?: () => void;
  onExportPdf?: () => void;
  onPrint?: () => void;
}

export function DocumentHeader({
  editor,
  isBusy = false,
  autoSaveEnabled,
  onToggleAutoSave,
  saveStatusText,
  onNew,
  onOpen,
  recentFiles = [],
  onOpenRecent,
  onClearRecent,
  onSave,
  onSaveAs,
  onExportPdf,
  onPrint,
}: DocumentHeaderProps) {
  const fileName = useDocumentStore((state) => state.fileName);
  const currentPath = useDocumentStore((state) => state.currentPath);
  const isDirty = useDocumentStore((state) => state.isDirty);

  const [newMenuOpen, setNewMenuOpen] = useState(false);
  const [recentMenuOpen, setRecentMenuOpen] = useState(false);
  const recentMenuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!recentMenuOpen) return;
    const handlePointerDown = (event: MouseEvent) => {
      if (
        recentMenuRef.current &&
        !recentMenuRef.current.contains(event.target as Node)
      ) {
        setRecentMenuOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setRecentMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [recentMenuOpen]);

  // Uncontrolled fallback for auto-save toggle if not controlled
  const [internalAutoSave, setInternalAutoSave] = useState(() => {
    return localStorage.getItem(AUTO_SAVE_STORAGE_KEY) === "true";
  });

  const resolvedAutoSave = autoSaveEnabled ?? internalAutoSave;

  const handleToggle = () => {
    const next = !resolvedAutoSave;
    if (onToggleAutoSave) {
      onToggleAutoSave(next);
    } else {
      setInternalAutoSave(next);
      localStorage.setItem(AUTO_SAVE_STORAGE_KEY, String(next));
    }
  };

  const canUndo = editor?.can().undo() ?? false;
  const canRedo = editor?.can().redo() ?? false;
  const handleExport = onExportPdf ?? onPrint;

  const handleNew = (preset: PageSizePreset, dir: TextDirection) => {
    setNewMenuOpen(false);
    onNew?.(preset, dir);
  };

  const autoSaveTooltip =
    !currentPath && resolvedAutoSave
      ? "Auto-Save is on (save file once to activate)"
      : "Automatically save changes every 30s";

  return (
    <header
      className="kaghaz-no-print flex h-11 shrink-0 items-center justify-between border-b border-slate-200 bg-slate-50 px-3 select-none lg:grid lg:grid-cols-[1fr_auto_1fr]"
      data-testid="document-header"
    >
      <div className="flex items-center gap-2">
        <div className="flex items-center gap-2 pr-2">
          <img
            src="/kaghaz-icon.png"
            alt="Kaghaz"
            className="h-7 w-7 rounded-md object-contain shadow-xs"
          />
          <span className="text-sm font-semibold tracking-tight text-slate-800">
            Kaghaz
          </span>
        </div>

        <div className="h-5 w-px bg-slate-200" />

        {/* File Operations */}
        <div className="relative flex items-center gap-1">
          <button
            type="button"
            disabled={isBusy}
            onClick={() => {
              setRecentMenuOpen(false);
              setNewMenuOpen((prev) => !prev);
            }}
            className="inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-200/70 disabled:opacity-40"
            title="New Document (Ctrl+N)"
          >
            <FilePlus2 className="h-3.5 w-3.5" />
            <span>New</span>
          </button>

          {newMenuOpen && (
            <div
              className="absolute top-full left-0 z-50 mt-1 w-52 rounded-lg border border-slate-200 bg-white p-1 shadow-lg"
              onMouseLeave={() => setNewMenuOpen(false)}
            >
              <button
                type="button"
                onClick={() => handleNew("a4", "auto")}
                className="flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-left text-xs text-slate-700 hover:bg-slate-100"
              >
                <span>Blank A4 (Auto BiDi)</span>
                <span className="text-[10px] text-slate-400">210×297</span>
              </button>
              <button
                type="button"
                onClick={() => handleNew("a4", "rtl")}
                className="flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-left text-xs text-slate-700 hover:bg-slate-100"
              >
                <span>Blank A4 (Persian RTL)</span>
                <span className="text-[10px] text-slate-400">راست‌به‌چپ</span>
              </button>
              <button
                type="button"
                onClick={() => handleNew("letter", "ltr")}
                className="flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-left text-xs text-slate-700 hover:bg-slate-100"
              >
                <span>Blank US Letter (LTR)</span>
                <span className="text-[10px] text-slate-400">8.5×11"</span>
              </button>
            </div>
          )}

          <div className="relative flex items-center" ref={recentMenuRef}>
            <button
              type="button"
              disabled={isBusy || !onOpen}
              onClick={onOpen}
              className="inline-flex items-center gap-1.5 rounded-l-md px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-200/70 disabled:opacity-40"
              title="Open .docx (Ctrl+O)"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              <span>Open</span>
            </button>
            <button
              type="button"
              disabled={isBusy || !onOpenRecent}
              onClick={() => {
                setNewMenuOpen(false);
                setRecentMenuOpen((prev) => !prev);
              }}
              className="inline-flex items-center rounded-r-md px-1 py-1 text-slate-600 hover:bg-slate-200/70 disabled:opacity-40"
              title="Recent Files"
              aria-label="Recent Files"
              aria-expanded={recentMenuOpen}
              data-testid="recent-files-toggle"
            >
              <ChevronDown className="h-3 w-3" />
            </button>

            {recentMenuOpen && (
              <div
                className="absolute top-full left-0 z-50 mt-1 w-72 rounded-lg border border-slate-200 bg-white p-1 shadow-lg"
                data-testid="recent-files-menu"
              >
                <div className="px-2.5 py-1 text-[10px] font-semibold tracking-wider text-slate-400 uppercase">
                  Recent Files
                </div>
                {recentFiles.length === 0 ? (
                  <div className="px-2.5 py-3 text-center text-xs text-slate-400">
                    No recent files
                  </div>
                ) : (
                  <>
                    <div className="max-h-64 overflow-y-auto">
                      {recentFiles.map((item) => {
                        const parentDir = getParentFolder(item.path);
                        return (
                          <button
                            key={item.path}
                            type="button"
                            onClick={() => {
                              setRecentMenuOpen(false);
                              onOpenRecent?.(item.path);
                            }}
                            title={item.path}
                            className="flex w-full items-start gap-2 rounded-md px-2.5 py-1.5 text-left hover:bg-slate-100"
                          >
                            <Clock className="mt-0.5 h-3.5 w-3.5 shrink-0 text-slate-400" />
                            <div className="min-w-0 flex-1">
                              <div className="truncate text-xs font-medium text-slate-700">
                                {item.name}
                              </div>
                              {parentDir && (
                                <div className="truncate text-[10px] text-slate-400">
                                  {parentDir}
                                </div>
                              )}
                            </div>
                          </button>
                        );
                      })}
                    </div>
                    <div className="my-1 h-px bg-slate-100" />
                    <button
                      type="button"
                      onClick={() => {
                        setRecentMenuOpen(false);
                        onClearRecent?.();
                      }}
                      className="flex w-full items-center gap-1.5 rounded-md px-2.5 py-1.5 text-left text-xs text-slate-500 hover:bg-rose-50 hover:text-rose-600"
                      data-testid="clear-recent-files"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      <span>Clear Recent</span>
                    </button>
                  </>
                )}
              </div>
            )}
          </div>

          <button
            type="button"
            disabled={isBusy || !onSave}
            onClick={onSave}
            className="inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-200/70 disabled:opacity-40"
            title="Save .docx (Ctrl+S)"
          >
            <Save className="h-3.5 w-3.5" />
            <span>Save</span>
          </button>

          <button
            type="button"
            disabled={isBusy || !onSaveAs}
            onClick={onSaveAs}
            className="inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-200/70 disabled:opacity-40"
            title="Save As .docx (Ctrl+Shift+S)"
          >
            <SaveAll className="h-3.5 w-3.5" />
            <span>Save As</span>
          </button>
        </div>

        <div className="h-5 w-px bg-slate-200" />

        {/* Undo / Redo / Export PDF */}
        <div className="flex items-center gap-0.5">
          <button
            type="button"
            disabled={!canUndo}
            onClick={() => editor?.chain().focus().undo().run()}
            className="rounded-md p-1.5 text-slate-600 hover:bg-slate-200/70 disabled:opacity-35"
            title="Undo (Ctrl+Z)"
            aria-label="Undo"
          >
            <Undo2 className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            disabled={!canRedo}
            onClick={() => editor?.chain().focus().redo().run()}
            className="rounded-md p-1.5 text-slate-600 hover:bg-slate-200/70 disabled:opacity-35"
            title="Redo (Ctrl+Y / Ctrl+Shift+Z)"
            aria-label="Redo"
          >
            <Redo2 className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            disabled={isBusy || !handleExport}
            onClick={handleExport}
            className="inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-200/70 disabled:opacity-40"
            title="Export PDF (Ctrl+P)"
            aria-label="Export PDF"
          >
            <FileDown className="h-3.5 w-3.5" />
            <span>Export PDF</span>
          </button>
        </div>
      </div>

      {/* Document Filename & Dirty Indicator / Save Status */}
      <div
        className="flex items-center gap-2 rounded-md border border-slate-200/80 bg-white px-3 py-1 shadow-2xs justify-self-center"
        title={currentPath ?? "Unsaved document"}
      >
        <span
          className="max-w-[260px] truncate text-xs font-medium text-slate-800"
          data-testid="document-filename"
        >
          {fileName}
        </span>
        {isDirty && (
          <span
            className="inline-flex items-center gap-1 rounded-full bg-amber-50 px-1.5 py-0.5 text-[10px] font-medium text-amber-700 ring-1 ring-amber-200"
            data-testid="dirty-indicator"
          >
            <span className="h-1.5 w-1.5 rounded-full bg-amber-500" />
            Unsaved
          </span>
        )}
        {!isDirty && saveStatusText && (
          <span
            className="text-[11px] font-medium text-emerald-600"
            data-testid="save-status-text"
          >
            {saveStatusText}
          </span>
        )}
      </div>

      {/* Right Side: Auto-Save Toggle */}
      <div className="flex items-center justify-end gap-2">
        <div
          className="flex items-center gap-1.5 text-xs text-slate-600"
          title={autoSaveTooltip}
        >
          <span className="font-medium">Auto-Save</span>
          <button
            type="button"
            role="switch"
            aria-checked={resolvedAutoSave}
            aria-label="Auto-Save"
            data-testid="autosave-toggle"
            onClick={handleToggle}
            className={`relative inline-flex h-5 w-9 shrink-0 cursor-pointer rounded-full border-2 border-transparent transition-colors duration-200 ease-in-out focus:ring-2 focus:ring-blue-500 focus:outline-hidden ${
              resolvedAutoSave ? "bg-blue-600" : "bg-slate-300"
            }`}
          >
            <span
              className={`pointer-events-none inline-block h-4 w-4 transform rounded-full bg-white shadow-xs ring-0 transition duration-200 ease-in-out ${
                resolvedAutoSave ? "translate-x-4" : "translate-x-0"
              }`}
            />
          </button>
        </div>
      </div>
    </header>
  );
}
