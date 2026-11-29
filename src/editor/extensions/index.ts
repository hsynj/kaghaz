import type { Extensions } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import type { PageSetup } from "../../types/ast";
import type { ResolvedDirection } from "../bidi/detectDirection";
import { PersianInput } from "../bidi/persianInput";
import {
  KaghazKeyboardShortcuts,
  keyboardShortcutsPluginKey,
} from "./KeyboardShortcuts";
import {
  KaghazBulletList,
  KaghazListItem,
  KaghazOrderedList,
} from "./ListConfig";
import {
  PaginationExtension,
  type PaginationMetrics,
  type PaginationProgressPayload,
  type PaginationStorage,
  paginationPluginKey,
} from "./Pagination";
import { KaghazHeading, KaghazParagraph } from "./ParagraphLayout";
import {
  MAX_RENDERED_DECORATIONS,
  SearchReplaceExtension,
  buildSearchDecorations,
  findSearchMatches,
  normalizePersianChars,
  searchReplacePluginKey,
  type SearchMatch,
  type SearchReplacePluginState,
  type SetSearchQueryOptions,
} from "./SearchReplace";
import {
  KaghazTable,
  KaghazTableCell,
  KaghazTableHeader,
  KaghazTableRow,
} from "./TableConfig";
import { TextDirectionExtension } from "./TextDirection";
import {
  KaghazImage,
  KaghazLink,
  KaghazTextStyle,
  KaghazUnderline,
  ScriptPositionMark,
  SectionBreakNode,
  TabNode,
} from "./TypographyMarks";

export interface KaghazExtensionsOptions {
  defaultFallbackDirection?: ResolvedDirection;
  pageSetup?: PageSetup;
  zoomScale?: number;
  onPaginationMetricsChange?: (metrics: PaginationMetrics) => void;
  onPaginationProgress?: (progress: PaginationProgressPayload) => void;
}

export function createKaghazExtensions(
  options: KaghazExtensionsOptions = {},
): Extensions {
  const defaultFallback = options.defaultFallbackDirection ?? "ltr";

  return [
    StarterKit.configure({
      paragraph: false,
      heading: false,
      bulletList: false,
      orderedList: false,
      listItem: false,
      underline: false,
      link: false,
    }),
    KaghazParagraph,
    KaghazHeading.configure({
      levels: [1, 2, 3, 4, 5, 6],
    }),
    KaghazBulletList,
    KaghazOrderedList,
    KaghazListItem,
    KaghazTextStyle,
    KaghazUnderline,
    ScriptPositionMark,
    KaghazLink,
    KaghazImage,
    TabNode,
    SectionBreakNode,
    KaghazTable,
    KaghazTableRow,
    KaghazTableCell,
    KaghazTableHeader,
    TextDirectionExtension.configure({
      defaultFallback,
    }),
    KaghazKeyboardShortcuts,
    PersianInput,
    SearchReplaceExtension,
    PaginationExtension.configure({
      pageSetup: options.pageSetup,
      zoomScale: options.zoomScale,
      onMetricsChange: options.onPaginationMetricsChange,
      onProgress: options.onPaginationProgress,
    }),
  ];
}

export {
  KaghazBulletList,
  KaghazHeading,
  KaghazImage,
  KaghazKeyboardShortcuts,
  KaghazLink,
  keyboardShortcutsPluginKey,
  KaghazListItem,
  KaghazOrderedList,
  KaghazParagraph,
  KaghazTable,
  KaghazTableCell,
  KaghazTableHeader,
  KaghazTableRow,
  KaghazTextStyle,
  KaghazUnderline,
  MAX_RENDERED_DECORATIONS,
  PaginationExtension,
  paginationPluginKey,
  PersianInput,
  ScriptPositionMark,
  SearchReplaceExtension,
  SectionBreakNode,
  TabNode,
  TextDirectionExtension,
  buildSearchDecorations,
  findSearchMatches,
  normalizePersianChars,
  searchReplacePluginKey,
  type PaginationMetrics,
  type PaginationProgressPayload,
  type PaginationStorage,
  type SearchMatch,
  type SearchReplacePluginState,
  type SetSearchQueryOptions,
};
