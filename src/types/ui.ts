// ============================================================================
// Kaghaz Frontend UI & Workspace State Types
// Target file: src/types/ui.ts
// ============================================================================

import type { PageMargins, TextDirection } from "./ast";
import type { AppErrorCode } from "./ipc";

export type RibbonTab = "home" | "insert" | "layout";

export type MarginPreset = "normal" | "narrow" | "wide" | "custom";

export interface MarginPresetSpec {
  id: Exclude<MarginPreset, "custom">;
  label: string;
  margins: PageMargins;
}

export type ToastSeverity = "info" | "success" | "warning" | "error";

export interface ToastMessage {
  id: string;
  severity: ToastSeverity;
  title: string;
  message: string;
  details?: string;
  errorCode?: AppErrorCode;
  durationMs?: number;
}

export interface DocumentStats {
  wordCount: number;
  characterCount: number;
  characterCountNoSpaces: number;
}

export interface FontPresetOption {
  label: string;
  fontFamily: string;
  csFontFamily: string;
  scriptHint: "mixed" | "latin" | "persian";
}

export interface ZoomConfig {
  min: number;
  max: number;
  step: number;
  defaultPercent: number;
}

export const ZOOM_CONFIG: ZoomConfig = {
  min: 50,
  max: 200,
  step: 10,
  defaultPercent: 100,
};

export interface ActiveEditorFormatting {
  direction: TextDirection;
  isBold: boolean;
  isItalic: boolean;
  isUnderline: boolean;
  isStrike: boolean;
}
