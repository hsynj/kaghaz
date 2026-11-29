import { NodeViewWrapper, type NodeViewProps } from "@tiptap/react";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ChangeEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { twipsToPx } from "../../bridge/units";
import type { TextAlignment } from "../../types/ast";

const MIN_IMAGE_WIDTH_PX = 40;
const FALLBACK_MAX_WIDTH_PX = 602;
const TWIPS_PER_PX = 15;

type CornerHandle = "nw" | "ne" | "sw" | "se";
type ImageAlignment = "left" | "center" | "right";
type ImageWrapMode = "inline" | "behind" | "inFront";

function clampOpacity(value: unknown): number {
  const num = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(num)) {
    return 1;
  }
  return Math.min(1, Math.max(0.1, Math.round(num * 100) / 100));
}

function parseWrapMode(value: unknown): ImageWrapMode {
  if (value === "behind" || value === "inFront" || value === "inline") {
    return value;
  }
  return "inline";
}

interface SizePx {
  width: number;
  height: number;
}

function pxToTwips(px: number): number {
  return Math.round(px * TWIPS_PER_PX);
}

function getZoomScale(el: HTMLElement | null): number {
  if (!el || typeof window === "undefined") {
    return 1;
  }
  const sheet = el.closest(".kaghaz-page-sheet") as HTMLElement | null;
  if (!sheet) {
    return 1;
  }
  const raw = window.getComputedStyle(sheet).getPropertyValue("--zoom-scale").trim();
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 1;
}

function getPrintableWidthPx(el: HTMLElement | null): number {
  if (!el) {
    return FALLBACK_MAX_WIDTH_PX;
  }
  const container =
    (el.closest(".kaghaz-sheet-content") as HTMLElement | null) ??
    (el.closest(".ProseMirror") as HTMLElement | null);
  if (container && container.clientWidth > MIN_IMAGE_WIDTH_PX) {
    return Math.floor(container.clientWidth);
  }
  return FALLBACK_MAX_WIDTH_PX;
}

function readParentAlignment(props: NodeViewProps): TextAlignment | null {
  const pos = typeof props.getPos === "function" ? props.getPos() : undefined;
  if (typeof pos !== "number") {
    return null;
  }
  try {
    const $pos = props.editor.state.doc.resolve(pos);
    const parent = $pos.parent;
    if (parent.type.name === "paragraph" || parent.type.name === "heading") {
      const align = parent.attrs.alignment as TextAlignment | undefined;
      return align ?? "start";
    }
  } catch {
    return null;
  }
  return null;
}

export function ImageNodeView(props: NodeViewProps) {
  const { node, updateAttributes, selected, deleteNode, editor, getPos } = props;

  const wrapperRef = useRef<HTMLSpanElement | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const cleanupDragRef = useRef<(() => void) | null>(null);
  const latestDraftRef = useRef<SizePx | null>(null);
  const draftOpacityRef = useRef<number | null>(null);

  const [draftSize, setDraftSize] = useState<SizePx | null>(null);
  const [draftOpacity, setDraftOpacity] = useState<number | null>(null);
  const [isResizing, setIsResizing] = useState(false);

  const src = String(node.attrs.src ?? "");
  const alt = typeof node.attrs.alt === "string" ? node.attrs.alt : "";
  const mimeType =
    typeof node.attrs.mimeType === "string" && node.attrs.mimeType.length > 0
      ? node.attrs.mimeType
      : "image/png";

  const widthTwips =
    typeof node.attrs.widthTwips === "number" && node.attrs.widthTwips > 0
      ? node.attrs.widthTwips
      : null;
  const heightTwips =
    typeof node.attrs.heightTwips === "number" && node.attrs.heightTwips > 0
      ? node.attrs.heightTwips
      : null;
  const opacity = clampOpacity(node.attrs.opacity);
  const wrapMode = parseWrapMode(node.attrs.wrapMode);

  const attrWidthPx =
    widthTwips !== null ? Math.max(1, Math.round(twipsToPx(widthTwips))) : null;
  const attrHeightPx =
    heightTwips !== null ? Math.max(1, Math.round(twipsToPx(heightTwips))) : null;

  const displayWidthPx = draftSize?.width ?? attrWidthPx;
  const displayHeightPx = draftSize?.height ?? attrHeightPx;

  useEffect(() => {
    return () => {
      cleanupDragRef.current?.();
      cleanupDragRef.current = null;
    };
  }, []);

  const resolveCurrentMetrics = useCallback((): {
    width: number;
    height: number;
    aspectRatio: number;
    maxWidth: number;
  } => {
    const maxWidth = getPrintableWidthPx(wrapperRef.current);
    const img = imgRef.current;

    let width = attrWidthPx ?? 0;
    let height = attrHeightPx ?? 0;

    if (img) {
      if (width <= 0) {
        const renderedW = img.clientWidth || img.naturalWidth;
        if (renderedW > 0) {
          width = renderedW;
        }
      }
      if (height <= 0) {
        const renderedH = img.clientHeight || img.naturalHeight;
        if (renderedH > 0) {
          height = renderedH;
        }
      }
    }

    if (width <= 0) {
      width = Math.min(300, maxWidth);
    }
    if (height <= 0) {
      if (img && img.naturalWidth > 0 && img.naturalHeight > 0) {
        height = Math.round(width * (img.naturalHeight / img.naturalWidth));
      } else {
        height = Math.round(width * 0.75);
      }
    }

    const aspectRatio =
      height > 0
        ? width / height
        : img && img.naturalWidth > 0 && img.naturalHeight > 0
          ? img.naturalWidth / img.naturalHeight
          : 1;

    return {
      width: Math.max(MIN_IMAGE_WIDTH_PX, Math.round(width)),
      height: Math.max(1, Math.round(height)),
      aspectRatio: aspectRatio > 0 ? aspectRatio : 1,
      maxWidth: Math.max(MIN_IMAGE_WIDTH_PX, maxWidth),
    };
  }, [attrHeightPx, attrWidthPx]);

  const commitDimensionsPx = useCallback(
    (widthPx: number, heightPx: number) => {
      const clampedW = Math.max(MIN_IMAGE_WIDTH_PX, Math.round(widthPx));
      const clampedH = Math.max(1, Math.round(heightPx));
      updateAttributes({
        widthTwips: pxToTwips(clampedW),
        heightTwips: pxToTwips(clampedH),
      });
    },
    [updateAttributes],
  );

  const handleResizePointerDown = useCallback(
    (corner: CornerHandle) => (event: ReactPointerEvent<HTMLButtonElement>) => {
      if (!editor.isEditable) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();

      cleanupDragRef.current?.();

      const { width: startWidth, height: startHeight, aspectRatio, maxWidth } =
        resolveCurrentMetrics();
      const zoomScale = getZoomScale(wrapperRef.current);
      const startX = event.clientX;
      const signX = corner === "nw" || corner === "sw" ? -1 : 1;

      latestDraftRef.current = { width: startWidth, height: startHeight };
      setDraftSize({ width: startWidth, height: startHeight });
      setIsResizing(true);

      const handlePointerMove = (moveEvent: PointerEvent) => {
        const deltaX = (moveEvent.clientX - startX) / zoomScale;
        const nextWidth = Math.round(
          Math.min(maxWidth, Math.max(MIN_IMAGE_WIDTH_PX, startWidth + deltaX * signX)),
        );
        const nextHeight = Math.max(1, Math.round(nextWidth / aspectRatio));
        const nextSize = { width: nextWidth, height: nextHeight };
        latestDraftRef.current = nextSize;
        setDraftSize(nextSize);
      };

      const finishResize = () => {
        window.removeEventListener("pointermove", handlePointerMove);
        window.removeEventListener("pointerup", finishResize);
        window.removeEventListener("pointercancel", finishResize);
        cleanupDragRef.current = null;

        const finalSize = latestDraftRef.current;
        latestDraftRef.current = null;
        setDraftSize(null);
        setIsResizing(false);

        if (finalSize) {
          commitDimensionsPx(finalSize.width, finalSize.height);
        }
      };

      window.addEventListener("pointermove", handlePointerMove);
      window.addEventListener("pointerup", finishResize);
      window.addEventListener("pointercancel", finishResize);

      cleanupDragRef.current = () => {
        window.removeEventListener("pointermove", handlePointerMove);
        window.removeEventListener("pointerup", finishResize);
        window.removeEventListener("pointercancel", finishResize);
      };
    },
    [commitDimensionsPx, editor.isEditable, resolveCurrentMetrics],
  );

  const handlePresetWidth = useCallback(
    (fraction: 0.25 | 0.5 | 1) => {
      const { aspectRatio, maxWidth } = resolveCurrentMetrics();
      const targetWidth = Math.max(
        MIN_IMAGE_WIDTH_PX,
        Math.min(maxWidth, Math.round(maxWidth * fraction)),
      );
      const targetHeight = Math.max(1, Math.round(targetWidth / aspectRatio));
      commitDimensionsPx(targetWidth, targetHeight);
    },
    [commitDimensionsPx, resolveCurrentMetrics],
  );

  const handleAlign = useCallback(
    (alignment: ImageAlignment) => {
      const pos = typeof getPos === "function" ? getPos() : undefined;
      if (typeof pos !== "number") {
        return;
      }
      const $pos = editor.state.doc.resolve(pos);
      const parent = $pos.parent;
      if (parent.type.name === "paragraph" || parent.type.name === "heading") {
        const parentPos = $pos.before($pos.depth);
        const tr = editor.state.tr.setNodeMarkup(parentPos, undefined, {
          ...parent.attrs,
          alignment,
        });
        editor.view.dispatch(tr);
      }
    },
    [editor, getPos],
  );

  const handleOpacityInput = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => {
      const percent = Number(event.target.value);
      const nextOpacity = clampOpacity(percent / 100);
      draftOpacityRef.current = nextOpacity;
      setDraftOpacity(nextOpacity);
    },
    [],
  );

  const commitOpacity = useCallback(() => {
    const pending = draftOpacityRef.current;
    if (pending === null) {
      return;
    }
    draftOpacityRef.current = null;
    setDraftOpacity(null);
    if (pending !== opacity) {
      updateAttributes({ opacity: pending });
    }
    const pos = typeof getPos === "function" ? getPos() : undefined;
    if (typeof pos === "number" && !editor.isDestroyed) {
      editor.commands.setNodeSelection(pos);
    }
  }, [editor, getPos, opacity, updateAttributes]);

  const handleWrapMode = useCallback(
    (nextWrapMode: ImageWrapMode) => {
      updateAttributes({ wrapMode: nextWrapMode });
    },
    [updateAttributes],
  );

  const handleToolbarMouseDown = useCallback(
    (event: ReactMouseEvent<HTMLDivElement>) => {
      event.stopPropagation();
      const target = event.target as HTMLElement | null;
      if (target?.tagName === "INPUT") {
        return;
      }
      event.preventDefault();
    },
    [],
  );

  const handleToolbarPointerDown = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      event.stopPropagation();
    },
    [],
  );

  const showControls = selected && editor.isEditable;
  const currentAlignment = showControls ? readParentAlignment(props) : null;
  const effectiveOpacity = draftOpacity ?? opacity;
  const opacityPercent = Math.round(effectiveOpacity * 100);

  const imgStyle: React.CSSProperties = {
    maxWidth: "100%",
    opacity: effectiveOpacity,
  };
  if (displayWidthPx && displayHeightPx) {
    imgStyle.width = `${displayWidthPx}px`;
    imgStyle.aspectRatio = `${displayWidthPx} / ${displayHeightPx}`;
    imgStyle.height = "auto";
  } else if (displayWidthPx) {
    imgStyle.width = `${displayWidthPx}px`;
    imgStyle.height = "auto";
  } else if (displayHeightPx) {
    imgStyle.height = `${displayHeightPx}px`;
  }

  return (
    <NodeViewWrapper
      as="span"
      ref={wrapperRef}
      draggable={false}
      className={`kaghaz-image-wrapper${showControls ? " kaghaz-image-wrapper--selected" : ""}${isResizing ? " kaghaz-image-wrapper--resizing" : ""}`}
      data-selected={showControls ? "true" : "false"}
      data-wrap-mode={wrapMode}
    >
      {showControls && (
        <div
          className="kaghaz-image-toolbar kaghaz-no-print"
          role="toolbar"
          aria-label="Image actions"
          contentEditable={false}
          draggable={false}
          onMouseDown={handleToolbarMouseDown}
          onPointerDown={handleToolbarPointerDown}
          onDragStart={(event) => {
            event.preventDefault();
            event.stopPropagation();
          }}
        >
          <button
            type="button"
            className="kaghaz-image-toolbar-btn"
            title="25% width"
            onClick={() => handlePresetWidth(0.25)}
          >
            25%
          </button>
          <button
            type="button"
            className="kaghaz-image-toolbar-btn"
            title="50% width"
            onClick={() => handlePresetWidth(0.5)}
          >
            50%
          </button>
          <button
            type="button"
            className="kaghaz-image-toolbar-btn"
            title="100% width"
            onClick={() => handlePresetWidth(1)}
          >
            100%
          </button>

          <span className="kaghaz-image-toolbar-sep" aria-hidden="true" />

          <button
            type="button"
            className={`kaghaz-image-toolbar-btn${currentAlignment === "left" ? " is-active" : ""}`}
            title="Align Left"
            aria-label="Align Left"
            aria-pressed={currentAlignment === "left"}
            onClick={() => handleAlign("left")}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round">
              <line x1="2" y1="3.5" x2="14" y2="3.5" />
              <line x1="2" y1="8" x2="10" y2="8" />
              <line x1="2" y1="12.5" x2="12" y2="12.5" />
            </svg>
          </button>
          <button
            type="button"
            className={`kaghaz-image-toolbar-btn${currentAlignment === "center" ? " is-active" : ""}`}
            title="Align Center"
            aria-label="Align Center"
            aria-pressed={currentAlignment === "center"}
            onClick={() => handleAlign("center")}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round">
              <line x1="2" y1="3.5" x2="14" y2="3.5" />
              <line x1="4" y1="8" x2="12" y2="8" />
              <line x1="3" y1="12.5" x2="13" y2="12.5" />
            </svg>
          </button>
          <button
            type="button"
            className={`kaghaz-image-toolbar-btn${currentAlignment === "right" ? " is-active" : ""}`}
            title="Align Right"
            aria-label="Align Right"
            aria-pressed={currentAlignment === "right"}
            onClick={() => handleAlign("right")}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round">
              <line x1="2" y1="3.5" x2="14" y2="3.5" />
              <line x1="6" y1="8" x2="14" y2="8" />
              <line x1="4" y1="12.5" x2="14" y2="12.5" />
            </svg>
          </button>

          <span className="kaghaz-image-toolbar-sep" aria-hidden="true" />

          <button
            type="button"
            className={`kaghaz-image-toolbar-btn${wrapMode === "inline" ? " is-active" : ""}`}
            title="Inline with Text"
            aria-label="Inline with Text"
            aria-pressed={wrapMode === "inline"}
            onClick={() => handleWrapMode("inline")}
          >
            Inline
          </button>
          <button
            type="button"
            className={`kaghaz-image-toolbar-btn${wrapMode === "behind" ? " is-active" : ""}`}
            title="Behind Text"
            aria-label="Behind Text"
            aria-pressed={wrapMode === "behind"}
            onClick={() => handleWrapMode("behind")}
          >
            Behind
          </button>
          <button
            type="button"
            className={`kaghaz-image-toolbar-btn${wrapMode === "inFront" ? " is-active" : ""}`}
            title="In Front of Text"
            aria-label="In Front of Text"
            aria-pressed={wrapMode === "inFront"}
            onClick={() => handleWrapMode("inFront")}
          >
            In Front
          </button>

          <span className="kaghaz-image-toolbar-sep" aria-hidden="true" />

          <label className="kaghaz-image-opacity-control" title="Image Opacity">
            <input
              type="range"
              className="kaghaz-image-opacity-slider"
              min={10}
              max={100}
              step={5}
              value={opacityPercent}
              aria-label="Image opacity"
              draggable={false}
              onDragStart={(event) => {
                event.preventDefault();
                event.stopPropagation();
              }}
              onMouseDown={(event) => event.stopPropagation()}
              onPointerDown={(event) => event.stopPropagation()}
              onChange={handleOpacityInput}
              onPointerUp={commitOpacity}
              onMouseUp={commitOpacity}
              onBlur={commitOpacity}
              onKeyUp={commitOpacity}
            />
            <span className="kaghaz-image-opacity-value">{opacityPercent}%</span>
          </label>

          <span className="kaghaz-image-toolbar-sep" aria-hidden="true" />

          <button
            type="button"
            className="kaghaz-image-toolbar-btn kaghaz-image-toolbar-btn--danger"
            title="Delete Image"
            aria-label="Delete Image"
            onClick={() => deleteNode()}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
              <path d="M3 4.5h10" />
              <path d="M6 4.5V3h4v1.5" />
              <path d="M4.5 4.5l.6 8.2a1 1 0 0 0 1 .8h3.8a1 1 0 0 0 1-.8l.6-8.2" />
            </svg>
          </button>
        </div>
      )}

      <img
        ref={imgRef}
        src={src}
        alt={alt}
        loading="lazy"
        decoding="async"
        draggable={false}
        width={displayWidthPx ?? undefined}
        height={displayHeightPx ?? undefined}
        data-mime-type={mimeType}
        data-wrap-mode={wrapMode}
        data-opacity={opacity < 1 ? String(opacity) : undefined}
        data-width-twips={widthTwips !== null ? String(widthTwips) : undefined}
        data-height-twips={heightTwips !== null ? String(heightTwips) : undefined}
        style={imgStyle}
      />

      {showControls && (
        <>
          <button
            type="button"
            className="kaghaz-image-handle kaghaz-image-handle--nw kaghaz-no-print"
            data-handle="nw"
            aria-label="Resize image from top-left corner"
            tabIndex={-1}
            contentEditable={false}
            onPointerDown={handleResizePointerDown("nw")}
          />
          <button
            type="button"
            className="kaghaz-image-handle kaghaz-image-handle--ne kaghaz-no-print"
            data-handle="ne"
            aria-label="Resize image from top-right corner"
            tabIndex={-1}
            contentEditable={false}
            onPointerDown={handleResizePointerDown("ne")}
          />
          <button
            type="button"
            className="kaghaz-image-handle kaghaz-image-handle--sw kaghaz-no-print"
            data-handle="sw"
            aria-label="Resize image from bottom-left corner"
            tabIndex={-1}
            contentEditable={false}
            onPointerDown={handleResizePointerDown("sw")}
          />
          <button
            type="button"
            className="kaghaz-image-handle kaghaz-image-handle--se kaghaz-no-print"
            data-handle="se"
            aria-label="Resize image from bottom-right corner"
            tabIndex={-1}
            contentEditable={false}
            onPointerDown={handleResizePointerDown("se")}
          />
        </>
      )}
    </NodeViewWrapper>
  );
}
