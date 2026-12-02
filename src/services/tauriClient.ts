import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow, type CloseRequestedEvent } from "@tauri-apps/api/window";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { createDefaultDocument, DEFAULT_FILE_NAME } from "../store/documentStore";
import type { KaghazDocument, PageSizePreset, TextDirection } from "../types/ast";
import {
  DOCX_LOAD_PROGRESS_EVENT,
  type AppErrorCode,
  type AppErrorPayload,
  type DocumentSession,
  type LoadProgressPayload,
  type RecoveryMeta,
  type RecoverySnapshot,
  type SaveDocumentRequest,
  type SaveDocumentResponse,
} from "../types/ipc";

const DOCX_DIALOG_FILTERS = [
  {
    name: "Word Document",
    extensions: ["docx"],
  },
];

export const PDF_DIALOG_FILTERS = [
  {
    name: "PDF Document",
    extensions: ["pdf"],
  },
];

const VALID_ERROR_CODES: ReadonlySet<AppErrorCode> = new Set([
  "IO_ERROR",
  "INVALID_ZIP",
  "MISSING_PART",
  "MALFORMED_OOXML",
  "UNSUPPORTED_SCHEMA",
  "VALIDATION_ERROR",
  "INTERNAL_ERROR",
]);

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isAppErrorCode(value: unknown): value is AppErrorCode {
  return typeof value === "string" && VALID_ERROR_CODES.has(value as AppErrorCode);
}

/** Returns `true` when running inside the Tauri v2 webview runtime. */
export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/**
 * Retrieves and atomically clears any pending `.docx` path passed via OS file association or CLI args.
 * Returns `null` outside the Tauri desktop runtime or when no startup file is pending.
 */
export async function takePendingOpenPath(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const pending = await invoke<string | null>("take_pending_open_path");
  return typeof pending === "string" && pending.trim().length > 0 ? pending : null;
}

/** Converts an arbitrary Tauri IPC rejection or JS exception into a structured `AppErrorPayload`. */
export function normalizeAppError(error: unknown): AppErrorPayload {
  if (isRecord(error) && isAppErrorCode(error.code) && typeof error.message === "string") {
    return {
      code: error.code,
      message: error.message,
      details: typeof error.details === "string" ? error.details : undefined,
    };
  }

  if (typeof error === "string") {
    try {
      const parsed: unknown = JSON.parse(error);
      if (isRecord(parsed) && isAppErrorCode(parsed.code) && typeof parsed.message === "string") {
        return {
          code: parsed.code,
          message: parsed.message,
          details: typeof parsed.details === "string" ? parsed.details : undefined,
        };
      }
    } catch {
      // Fall through to plain message payload.
    }
    return {
      code: "INTERNAL_ERROR",
      message: error,
    };
  }

  if (error instanceof Error) {
    return {
      code: "INTERNAL_ERROR",
      message: error.message,
    };
  }

  return {
    code: "INTERNAL_ERROR",
    message: "An unexpected error occurred during document operation.",
  };
}

/** Opens the native OS `.docx` file picker dialog. */
export async function pickOpenDocxPath(defaultPath?: string | null): Promise<string | null> {
  const selected = await open({
    title: "Open Word Document",
    multiple: false,
    directory: false,
    filters: DOCX_DIALOG_FILTERS,
    defaultPath: defaultPath ?? undefined,
  });

  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

/** Opens the native OS `.docx` Save As dialog. */
export async function pickSaveDocxPath(suggestedPathOrName?: string | null): Promise<string | null> {
  const selected = await save({
    title: "Save Word Document",
    filters: DOCX_DIALOG_FILTERS,
    defaultPath: suggestedPathOrName ?? DEFAULT_UNTITLED_FALLBACK,
  });

  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

/** Converts a document filename into a default `.pdf` export filename. */
export function toDefaultPdfFileName(docFileName?: string | null): string {
  const trimmed = docFileName?.trim();
  if (!trimmed) {
    return "Untitled.pdf";
  }
  const baseName = trimmed.replace(/\.docx$/i, "");
  if (!baseName) {
    return "Untitled.pdf";
  }
  return baseName.toLowerCase().endsWith(".pdf") ? baseName : `${baseName}.pdf`;
}

/** Opens the native OS `.pdf` Save As dialog. */
export async function pickSavePdfPath(suggestedName?: string | null): Promise<string | null> {
  const selected = await save({
    title: "Export PDF Document",
    filters: PDF_DIALOG_FILTERS,
    defaultPath: toDefaultPdfFileName(suggestedName),
  });

  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

const DEFAULT_UNTITLED_FALLBACK = DEFAULT_FILE_NAME;

/** Creates a new blank document session via Rust IPC (with browser preview fallback). */
export async function newDocument(
  preset?: PageSizePreset,
  defaultDirection?: TextDirection,
): Promise<DocumentSession> {
  if (!isTauriRuntime()) {
    return {
      filePath: null,
      fileName: DEFAULT_FILE_NAME,
      document: createDefaultDocument(preset ?? "a4", defaultDirection ?? "auto"),
    };
  }

  return invoke<DocumentSession>("new_document", {
    preset: preset ?? null,
    defaultDirection: defaultDirection ?? null,
  });
}

/** Subscribes to Rust `docx:load-progress` events emitted during `.docx` opening. */
export async function subscribeLoadProgress(
  onProgress: (payload: LoadProgressPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<LoadProgressPayload>(DOCX_LOAD_PROGRESS_EVENT, (event) => {
    onProgress(event.payload);
  });
}

export interface OpenDocxOptions {
  onFileSelected?: (fileName: string, filePath: string) => void;
}

/**
 * Opens and parses a `.docx` file via Tauri IPC.
 * If `path` is omitted (`undefined`), displays the native Open dialog first and returns `null` if cancelled.
 */
export async function openDocx(
  path?: string | null,
  options?: OpenDocxOptions,
): Promise<DocumentSession | null> {
  if (!isTauriRuntime()) {
    throw {
      code: "INTERNAL_ERROR",
      message: "Desktop Tauri runtime is required to open .docx files from disk.",
    } satisfies AppErrorPayload;
  }

  let targetPath = path ?? null;
  if (path === undefined) {
    const picked = await pickOpenDocxPath();
    if (!picked) {
      return null;
    }
    targetPath = picked;
  }

  if (targetPath) {
    const selectedName = targetPath.split(/[\\/]/).pop() || DEFAULT_FILE_NAME;
    options?.onFileSelected?.(selectedName, targetPath);
  }

  return invoke<DocumentSession | null>("open_docx", { path: targetPath });
}

/**
 * Validates and atomically saves a `KaghazDocument` to `.docx` via Tauri IPC.
 * If `request.filePath` is `null`, displays the native Save As dialog first and returns `{ saved: false, ... }` if cancelled.
 */
export async function saveDocx(
  request: SaveDocumentRequest,
  suggestedName?: string | null,
): Promise<SaveDocumentResponse> {
  if (!isTauriRuntime()) {
    throw {
      code: "INTERNAL_ERROR",
      message: "Desktop Tauri runtime is required to save .docx files to disk.",
    } satisfies AppErrorPayload;
  }

  let targetPath = request.filePath;
  if (!targetPath) {
    const picked = await pickSaveDocxPath(suggestedName ?? DEFAULT_FILE_NAME);
    if (!picked) {
      return {
        saved: false,
        filePath: null,
        fileName: null,
      };
    }
    targetPath = picked;
  }

  return invoke<SaveDocumentResponse>("save_docx", {
    request: {
      filePath: targetPath,
      document: request.document,
    },
  });
}

/** Exports a `KaghazDocument` to a PDF file at `outputPath` via Tauri IPC. */
export async function exportPdf(doc: KaghazDocument, outputPath: string): Promise<string> {
  if (!isTauriRuntime()) {
    throw {
      code: "INTERNAL_ERROR",
      message: "Desktop Tauri runtime is required to export PDF files to disk.",
    } satisfies AppErrorPayload;
  }

  return invoke<string>("export_pdf", { doc, outputPath });
}

export async function saveRecoverySnapshot(
  id: string,
  originalPath: string | null,
  title: string,
  doc: KaghazDocument,
): Promise<void> {
  if (!isTauriRuntime()) {
    return Promise.resolve();
  }
  return invoke<void>("save_recovery_snapshot", {
    id,
    originalPath: originalPath ?? null,
    title,
    doc,
  });
}

export async function listRecoverySnapshots(): Promise<RecoveryMeta[]> {
  if (!isTauriRuntime()) {
    return Promise.resolve([]);
  }
  return invoke<RecoveryMeta[]>("list_recovery_snapshots");
}

export async function loadRecoverySnapshot(id: string): Promise<RecoverySnapshot> {
  if (!isTauriRuntime()) {
    throw {
      code: "INTERNAL_ERROR",
      message: "Desktop Tauri runtime is required to load recovery snapshots.",
    } satisfies AppErrorPayload;
  }
  return invoke<RecoverySnapshot>("load_recovery_snapshot", { id });
}

export async function deleteRecoverySnapshot(id: string): Promise<void> {
  if (!isTauriRuntime()) {
    return Promise.resolve();
  }
  return invoke<void>("delete_recovery_snapshot", { id });
}

export async function subscribeWindowCloseRequested(
  handler: (event: CloseRequestedEvent) => void | Promise<void>,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return getCurrentWindow().onCloseRequested(handler);
}

export async function destroyCurrentWindow(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await getCurrentWindow().destroy();
}
