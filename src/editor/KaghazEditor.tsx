import { EditorContent, useEditor, type Editor, type JSONContent } from "@tiptap/react";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
} from "react";
import { TableToolbar } from "../components/TableToolbar/TableToolbar";
import { createDefaultPageSetup, useDocumentStore } from "../store/documentStore";
import type { TextDirection } from "../types/ast";
import type { DocumentStats } from "../types/ui";
import { PageCanvas } from "./PageCanvas";
import { detectDirection } from "./bidi/detectDirection";
import {
  createKaghazExtensions,
  paginationPluginKey,
  type PaginationMetrics,
  type PaginationProgressPayload,
  type PaginationStorage,
} from "./extensions";

export interface KaghazEditorProps {
  content?: JSONContent;
  /** Increment when an external document session loads to reset TipTap content without marking dirty. */
  sessionVersion?: number;
  editable?: boolean;
  onEditorReady?: (editor: Editor | null) => void;
  onContentChange?: (json: JSONContent) => void;
  onSelectionChange?: (editor: Editor) => void;
  onStatsChange?: (stats: DocumentStats) => void;
  onPaginationProgress?: (progress: PaginationProgressPayload) => void;
}

export function computeDocumentStats(editor: Editor): DocumentStats {
  const rawText = editor.state.doc.textBetween(
    0,
    editor.state.doc.content.size,
    "\n",
    " ",
  );
  const characterCount = rawText.replace(/\n/g, "").length;
  const characterCountNoSpaces = rawText.replace(/\s+/g, "").length;
  const trimmed = rawText.trim();
  const wordCount = trimmed.length > 0 ? trimmed.split(/\s+/).length : 0;

  return {
    wordCount,
    characterCount,
    characterCountNoSpaces,
  };
}

export function resolveSelectionDirection(
  editor: Editor,
  fallback: "ltr" | "rtl" = "ltr",
): TextDirection {
  const { $from } = editor.state.selection;
  for (let depth = $from.depth; depth >= 1; depth -= 1) {
    const node = $from.node(depth);
    if (
      node.type.name === "paragraph" ||
      node.type.name === "heading" ||
      node.type.name === "tableCell" ||
      node.type.name === "tableHeader"
    ) {
      const dir = node.attrs.dir as TextDirection | undefined;
      if (dir === "rtl" || dir === "ltr") {
        return dir;
      }
      return detectDirection(node.textContent, fallback);
    }
  }
  return fallback;
}

export function KaghazEditor({
  content,
  sessionVersion = 0,
  editable = true,
  onEditorReady,
  onContentChange,
  onSelectionChange,
  onStatsChange,
  onPaginationProgress,
}: KaghazEditorProps) {
  const storePageSetup = useDocumentStore(
    (state) => state.document.sections[0]?.pageSetup,
  );
  const pageSetup = useMemo(
    () => storePageSetup ?? createDefaultPageSetup(),
    [storePageSetup],
  );
  const zoomPercent = useDocumentStore((state) => state.zoomPercent);
  const zoomScale = Math.min(2, Math.max(0.5, zoomPercent / 100));
  const defaultDirection = pageSetup.defaultDirection ?? "auto";
  const setDirty = useDocumentStore((state) => state.setDirty);
  const setActiveDirection = useDocumentStore((state) => state.setActiveDirection);

  const fallbackDirection: "ltr" | "rtl" =
    defaultDirection === "rtl" ? "rtl" : "ltr";

  const [paginationMetrics, setPaginationMetrics] = useState<PaginationMetrics>({
    totalPages: 1,
    lastPageUsedHeightPx: 0,
    breakCount: 0,
  });

  const onEditorReadyRef = useRef(onEditorReady);
  onEditorReadyRef.current = onEditorReady;
  const onContentChangeRef = useRef(onContentChange);
  onContentChangeRef.current = onContentChange;
  const onSelectionChangeRef = useRef(onSelectionChange);
  onSelectionChangeRef.current = onSelectionChange;
  const onStatsChangeRef = useRef(onStatsChange);
  onStatsChangeRef.current = onStatsChange;
  const onPaginationProgressRef = useRef(onPaginationProgress);
  onPaginationProgressRef.current = onPaginationProgress;
  const fallbackRef = useRef(fallbackDirection);
  fallbackRef.current = fallbackDirection;
  const initialPageSetupRef = useRef(pageSetup);
  const initialZoomScaleRef = useRef(zoomScale);

  const forwardPaginationProgress = useCallback(
    (progress: PaginationProgressPayload) => {
      onPaginationProgressRef.current?.(progress);
    },
    [],
  );

  const lastAppliedSessionRef = useRef<number>(sessionVersion);

  const extensions = useMemo(
    () =>
      createKaghazExtensions({
        defaultFallbackDirection: fallbackDirection,
        pageSetup: initialPageSetupRef.current,
        zoomScale: initialZoomScaleRef.current,
        onPaginationMetricsChange: setPaginationMetrics,
        onPaginationProgress: forwardPaginationProgress,
      }),
    [fallbackDirection, forwardPaginationProgress],
  );

  const editor = useEditor({
    extensions,
    content: content ?? {
      type: "doc",
      content: [{ type: "paragraph" }],
    },
    editable,
    autofocus: "start",
    editorProps: {
      attributes: {
        class: "kaghaz-prosemirror focus:outline-none min-h-full",
        spellcheck: "true",
      },
    },
    onUpdate({ editor: updatedEditor }) {
      setDirty(true);
      setActiveDirection(
        resolveSelectionDirection(updatedEditor, fallbackRef.current),
      );
      onContentChangeRef.current?.(updatedEditor.getJSON());
      onStatsChangeRef.current?.(computeDocumentStats(updatedEditor));
    },
    onSelectionUpdate({ editor: selectedEditor }) {
      setActiveDirection(
        resolveSelectionDirection(selectedEditor, fallbackRef.current),
      );
      onSelectionChangeRef.current?.(selectedEditor);
    },
  });

  useEffect(() => {
    onEditorReadyRef.current?.(editor ?? null);
    if (editor) {
      setActiveDirection(
        resolveSelectionDirection(editor, fallbackRef.current),
      );
      onStatsChangeRef.current?.(computeDocumentStats(editor));
    }
    return () => {
      onEditorReadyRef.current?.(null);
    };
  }, [editor, setActiveDirection]);

  useEffect(() => {
    if (!editor) {
      return;
    }
    if (editor.isEditable !== editable) {
      editor.setEditable(editable);
    }
  }, [editor, editable]);

  useEffect(() => {
    if (!editor || !content) {
      return;
    }
    if (sessionVersion !== lastAppliedSessionRef.current) {
      lastAppliedSessionRef.current = sessionVersion;
      editor.commands.setContent(content, { emitUpdate: false });
      editor.commands.focus("start");
      setActiveDirection(
        resolveSelectionDirection(editor, fallbackRef.current),
      );
      onStatsChangeRef.current?.(computeDocumentStats(editor));
    }
  }, [content, editor, sessionVersion, setActiveDirection]);

  useEffect(() => {
    if (!editor || editor.isDestroyed) {
      return;
    }
    const storageMap = editor.storage as unknown as {
      kaghazPagination?: PaginationStorage;
    };
    if (storageMap.kaghazPagination) {
      storageMap.kaghazPagination.pageSetup = pageSetup;
      storageMap.kaghazPagination.zoomScale = zoomScale;
      storageMap.kaghazPagination.onMetricsChange = setPaginationMetrics;
      storageMap.kaghazPagination.onProgress = forwardPaginationProgress;
      if (editor.view && !editor.isDestroyed) {
        editor.view.dispatch(
          editor.state.tr
            .setMeta(paginationPluginKey, { remeasure: true })
            .setMeta("addToHistory", false),
        );
      }
    }
  }, [editor, pageSetup, zoomScale]);

  const handleSheetClick = useCallback(
    (event: MouseEvent<HTMLDivElement>) => {
      if (!editor || !editable) {
        return;
      }
      const target = event.target as HTMLElement | null;
      if (target?.closest(".ProseMirror")) {
        return;
      }
      editor.commands.focus("end");
    },
    [editable, editor],
  );

  return (
    <>
      <TableToolbar editor={editor} />
      <PageCanvas
        onSheetClick={handleSheetClick}
        totalPages={paginationMetrics.totalPages}
        lastPageUsedHeightPx={paginationMetrics.lastPageUsedHeightPx}
      >
        <EditorContent editor={editor} className="kaghaz-editor-content" />
      </PageCanvas>
    </>
  );
}

export default KaghazEditor;
