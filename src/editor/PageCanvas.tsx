import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  type CSSProperties,
  type MouseEvent,
  type ReactNode,
} from "react";
import { twipsToPx } from "../bridge/units";
import { createDefaultPageSetup, useDocumentStore } from "../store/documentStore";
import type { PageSetup } from "../types/ast";
import {
  formatPageNumber,
  resolveEffectivePageNumberFormat,
  resolveHeaderFooterDir,
} from "./extensions/Pagination";

export interface PageCanvasProps {
  children?: ReactNode;
  pageSetup?: PageSetup;
  zoomPercent?: number;
  className?: string;
  totalPages?: number;
  lastPageUsedHeightPx?: number;
  onSheetClick?: (event: MouseEvent<HTMLDivElement>) => void;
}

interface SheetCssVariables extends CSSProperties {
  "--page-width": string;
  "--page-min-height": string;
  "--margin-top": string;
  "--margin-right": string;
  "--margin-bottom": string;
  "--margin-left": string;
  "--zoom-scale": string;
  "--content-height": string;
}

function formatPx(value: number): string {
  return `${Number(value.toFixed(4))}px`;
}

function formatMmFromTwips(twips: number): string {
  const mm = Math.max(0, (twips / 1440) * 25.4);
  return `${Number(mm.toFixed(2))}mm`;
}

const PRINT_PAGE_STYLE_ID = "kaghaz-dynamic-print-page";

export function PageCanvas({
  children,
  pageSetup: propPageSetup,
  zoomPercent: propZoomPercent,
  className,
  totalPages = 1,
  lastPageUsedHeightPx = 0,
  onSheetClick,
}: PageCanvasProps) {
  const storePageSetup = useDocumentStore(
    (state) => state.document.sections[0]?.pageSetup,
  );
  const storeZoomPercent = useDocumentStore((state) => state.zoomPercent);

  const pageSetup = useMemo(
    () => propPageSetup ?? storePageSetup ?? createDefaultPageSetup(),
    [propPageSetup, storePageSetup],
  );
  const zoomPercent = propZoomPercent ?? storeZoomPercent;
  const zoomScale = Math.min(2, Math.max(0.5, zoomPercent / 100));

  const pageWidthPx = twipsToPx(pageSetup.widthTwips);
  const pageMinHeightPx = twipsToPx(pageSetup.heightTwips);
  const marginTopPx = Math.max(24, twipsToPx(pageSetup.margins.topTwips));
  const marginRightPx = twipsToPx(pageSetup.margins.rightTwips);
  const marginBottomPx = Math.max(24, twipsToPx(pageSetup.margins.bottomTwips));
  const marginLeftPx = twipsToPx(pageSetup.margins.leftTwips);
  const contentHeightPx = Math.max(
    120,
    twipsToPx(
      pageSetup.heightTwips -
        pageSetup.margins.topTwips -
        pageSetup.margins.bottomTwips,
    ),
  );

  const normalizedTotalPages = Math.max(1, totalPages);
  const trailingFillerPx =
    normalizedTotalPages > 1
      ? Math.max(0, contentHeightPx - lastPageUsedHeightPx)
      : 0;

  const deskRef = useRef<HTMLDivElement | null>(null);
  const scrollRatioRef = useRef<number>(0);
  const prevZoomScaleRef = useRef<number>(zoomScale);

  const handleDeskScroll = useCallback(() => {
    const desk = deskRef.current;
    if (!desk || desk.scrollHeight <= 0) {
      return;
    }
    scrollRatioRef.current = desk.scrollTop / desk.scrollHeight;
  }, []);

  useLayoutEffect(() => {
    if (prevZoomScaleRef.current === zoomScale) {
      return;
    }
    prevZoomScaleRef.current = zoomScale;
    const desk = deskRef.current;
    if (!desk || desk.scrollHeight <= 0) {
      return;
    }
    const targetRatio = scrollRatioRef.current;
    if (targetRatio > 0) {
      const maxScrollTop = Math.max(0, desk.scrollHeight - desk.clientHeight);
      desk.scrollTop = Math.min(
        maxScrollTop,
        Math.max(0, Math.round(targetRatio * desk.scrollHeight)),
      );
    }
  }, [zoomScale]);

  const frameStyle = {
    "--page-width": formatPx(pageWidthPx),
    "--page-min-height": formatPx(pageMinHeightPx),
  } as CSSProperties;

  const sheetStyle: SheetCssVariables = {
    "--page-width": formatPx(pageWidthPx),
    "--page-min-height": formatPx(pageMinHeightPx),
    "--margin-top": formatPx(marginTopPx),
    "--margin-right": formatPx(marginRightPx),
    "--margin-bottom": formatPx(marginBottomPx),
    "--margin-left": formatPx(marginLeftPx),
    "--zoom-scale": String(zoomScale),
    "--content-height": formatPx(contentHeightPx),
    // Use native CSS zoom instead of transform: scale() so WebKitGTK updates
    // scrollHeight/scrollWidth accurately without creating a giant GPU layer.
    zoom: zoomScale,
  };

  const sheetDir = resolveHeaderFooterDir(pageSetup);
  const effectiveNumFormat = resolveEffectivePageNumberFormat(pageSetup);
  const headerText = pageSetup.headerText?.trim() ?? "";
  const footerText = pageSetup.footerText?.trim() ?? "";
  const showPageNumbers = Boolean(pageSetup.showPageNumbers);
  const hasFooterContent = footerText.length > 0 || showPageNumbers;

  useEffect(() => {
    if (typeof document === "undefined" || !document.head) {
      return;
    }

    let styleEl = document.getElementById(
      PRINT_PAGE_STYLE_ID,
    ) as HTMLStyleElement | null;
    if (!styleEl) {
      styleEl = document.createElement("style");
      styleEl.id = PRINT_PAGE_STYLE_ID;
      document.head.appendChild(styleEl);
    }

    const widthMm = formatMmFromTwips(pageSetup.widthTwips);
    const heightMm = formatMmFromTwips(pageSetup.heightTwips);
    const marginTopMm = formatMmFromTwips(pageSetup.margins.topTwips);
    const marginRightMm = formatMmFromTwips(pageSetup.margins.rightTwips);
    const marginBottomMm = formatMmFromTwips(pageSetup.margins.bottomTwips);
    const marginLeftMm = formatMmFromTwips(pageSetup.margins.leftTwips);

    styleEl.textContent = `@page { size: ${widthMm} ${heightMm}; margin: ${marginTopMm} ${marginRightMm} ${marginBottomMm} ${marginLeftMm}; }`;

    return () => {
      styleEl?.remove();
    };
  }, [
    pageSetup.widthTwips,
    pageSetup.heightTwips,
    pageSetup.margins.topTwips,
    pageSetup.margins.rightTwips,
    pageSetup.margins.bottomTwips,
    pageSetup.margins.leftTwips,
  ]);

  return (
    <div
      ref={deskRef}
      onScroll={handleDeskScroll}
      className={className ? `kaghaz-desk ${className}` : "kaghaz-desk"}
      data-testid="kaghaz-desk"
    >
      <div
        className="kaghaz-page-scale-frame"
        style={frameStyle}
        data-testid="kaghaz-page-scale-frame"
      >
        <div
          className="kaghaz-page-sheet"
          style={sheetStyle}
          dir={sheetDir}
          onClick={onSheetClick}
          data-testid="kaghaz-page-sheet"
          data-preset={pageSetup.preset}
          data-orientation={pageSetup.orientation}
          data-zoom-percent={zoomPercent}
          data-total-pages={normalizedTotalPages}
          data-heavy-doc={normalizedTotalPages > 25 ? "true" : undefined}
        >
          <span
            aria-hidden="true"
            className="kaghaz-margin-corner kaghaz-margin-corner--tl"
          />
          <span
            aria-hidden="true"
            className="kaghaz-margin-corner kaghaz-margin-corner--tr"
          />
          <span
            aria-hidden="true"
            className="kaghaz-margin-corner kaghaz-margin-corner--bl"
          />
          <span
            aria-hidden="true"
            className="kaghaz-margin-corner kaghaz-margin-corner--br"
          />

          {/* Page 1 Header Zone */}
          <div
            className="kaghaz-page-header-zone kaghaz-page-header-zone--first"
            dir={sheetDir}
            style={{ height: formatPx(marginTopPx) }}
            data-testid="page-header-1"
            data-empty={headerText.length === 0 ? "true" : undefined}
          >
            <span className="kaghaz-hf-text">{headerText}</span>
          </div>

          <div
            className="kaghaz-sheet-content"
            data-testid="kaghaz-sheet-content"
          >
            {children}
          </div>

          {trailingFillerPx > 0 && (
            <div
              aria-hidden="true"
              className="kaghaz-page-break-filler"
              style={{ height: formatPx(trailingFillerPx) }}
            />
          )}

          {/* Final Page Footer Zone */}
          <div
            className="kaghaz-page-footer-zone kaghaz-page-footer-zone--last"
            dir={sheetDir}
            style={{ height: formatPx(marginBottomPx) }}
            data-testid={`page-footer-${normalizedTotalPages}`}
            data-empty={!hasFooterContent ? "true" : undefined}
          >
            <span className="kaghaz-hf-text">{footerText}</span>
            {showPageNumbers && (
              <span
                className="kaghaz-hf-page-number"
                data-testid={`page-number-${normalizedTotalPages}`}
              >
                {formatPageNumber(normalizedTotalPages, effectiveNumFormat)}
              </span>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

export default PageCanvas;
