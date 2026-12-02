// ============================================================================
// Kaghaz Tauri v2 IPC Payloads & Errors — Schema Version 1
// Target file: src/types/ipc.ts
// ============================================================================

import type { KaghazDocument } from "./ast";

export interface RecoveryMeta {
  id: string;
  originalPath: string | null;
  title: string;
  updatedAt: number;
  originalModifiedAt?: number | null;
}

export interface RecoverySnapshot {
  id: string;
  originalPath: string | null;
  title: string;
  updatedAt: number;
  document: KaghazDocument;
}

export interface DocumentSession {
  /** Absolute filesystem path, or null for unsaved "Untitled" documents */
  filePath: string | null;
  fileName: string;
  document: KaghazDocument;
}

export interface SaveDocumentRequest {
  /** Target path; if null, backend opens native Save As dialog */
  filePath: string | null;
  document: KaghazDocument;
}

export interface SaveDocumentResponse {
  saved: boolean; // false if user cancelled Save As dialog
  filePath: string | null;
  fileName: string | null;
}

export type AppErrorCode =
  | "IO_ERROR"
  | "INVALID_ZIP"
  | "MISSING_PART"
  | "MALFORMED_OOXML"
  | "UNSUPPORTED_SCHEMA"
  | "VALIDATION_ERROR"
  | "INTERNAL_ERROR";

export interface AppErrorPayload {
  code: AppErrorCode;
  message: string;
  details?: string;
}

export const DOCX_LOAD_PROGRESS_EVENT = "docx:load-progress" as const;

export type LoadProgressStage =
  | "reading_archive"
  | "parsing_xml"
  | "validating"
  | "rendering";

export interface LoadProgressPayload {
  stage: LoadProgressStage;
  percent: number;
  detail?: string;
}
