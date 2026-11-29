import { Extension } from "@tiptap/core";
import type { Node as PmNode } from "@tiptap/pm/model";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";
import { twipsToPx } from "../../bridge/units";
import { createDefaultPageSetup } from "../../store/documentStore";
import type { PageNumberFormat, PageSetup } from "../../types/ast";

export const PAGE_DESK_GAP_PX = 24;
export const PAGINATION_DOC_DEBOUNCE_MS = 150;
export const PAGINATION_IMAGE_DEBOUNCE_MS = 300;
export const PAGINATION_REMEASURE_DEBOUNCE_MS = 50;
export const PAGINATION_FILLER_TOLERANCE_PX = 2;
export const PAGINATION_BLOCKS_PER_FRAME = 100;
export const PAGINATION_MAX_PAGES = 2000;

const DEFAULT_BLOCK_MARGIN_BOTTOM_PX = 10.67;

export interface PageBreakSpec {
  pos: number;
  fillerPx: number;
  pageNum: number;
}

export interface PaginationMetrics {
  totalPages: number;
  lastPageUsedHeightPx: number;
  breakCount: number;
}

export interface PaginationProgressPayload {
  scannedBlocks: number;
  totalBlocks: number;
  currentPage: number;
  done: boolean;
}

export interface PaginationOptions {
  pageSetup?: PageSetup;
  zoomScale?: number;
  onMetricsChange?: (metrics: PaginationMetrics) => void;
  onProgress?: (progress: PaginationProgressPayload) => void;
}

export interface PaginationStorage {
  pageSetup: PageSetup;
  zoomScale: number;
  onMetricsChange?: (metrics: PaginationMetrics) => void;
  onProgress?: (progress: PaginationProgressPayload) => void;
  metrics: PaginationMetrics;
  dispatchCount: number;
}

export interface PaginationPluginState {
  decorations: DecorationSet;
  breaks: PageBreakSpec[];
  renderKey: string;
  remeasureNonce: number;
  lastTxWasPagination: boolean;
}

interface PaginationMetaPayload {
  decorations?: DecorationSet;
  breaks?: PageBreakSpec[];
  renderKey?: string;
  remeasure?: boolean;
}

export const paginationPluginKey = new PluginKey<PaginationPluginState>(
  "kaghazPagination",
);

const PERSIAN_DIGITS = ["۰", "۱", "۲", "۳", "۴", "۵", "۶", "۷", "۸", "۹"] as const;

/** Formats an integer page number using Western (`decimal`) or Persian (`persian`) digits. */
export function formatPageNumber(
  pageNumber: number,
  format: PageNumberFormat,
): string {
  const raw = String(Math.max(1, Math.trunc(pageNumber)));
  if (format !== "persian") {
    return raw;
  }
  return raw.replace(/\d/g, (digit) => PERSIAN_DIGITS[Number(digit)] ?? digit);
}

/** Resolves effective page numbering format, defaulting RTL sections to Persian numerals. */
export function resolveEffectivePageNumberFormat(
  pageSetup: PageSetup,
): PageNumberFormat {
  if (pageSetup.pageNumberFormat) {
    return pageSetup.pageNumberFormat;
  }
  return pageSetup.defaultDirection === "rtl" ? "persian" : "decimal";
}

/** Resolves CSS/HTML `dir` attribute for page header & footer zones. */
export function resolveHeaderFooterDir(
  pageSetup: PageSetup,
): "ltr" | "rtl" | "auto" {
  if (pageSetup.defaultDirection === "rtl") {
    return "rtl";
  }
  if (pageSetup.defaultDirection === "ltr") {
    return "ltr";
  }
  return "auto";
}

/**
 * Compares two computed break lists with a configurable pixel tolerance on `fillerPx`
 * so subpixel rounding never causes spurious ProseMirror dispatches.
 */
export function breaksMatchWithTolerance(
  prev: readonly PageBreakSpec[],
  next: readonly PageBreakSpec[],
  tolerancePx = PAGINATION_FILLER_TOLERANCE_PX,
): boolean {
  if (prev.length !== next.length) {
    return false;
  }
  for (let i = 0; i < prev.length; i += 1) {
    const a = prev[i];
    const b = next[i];
    if (
      a.pos !== b.pos ||
      a.pageNum !== b.pageNum ||
      Math.abs(a.fillerPx - b.fillerPx) > tolerancePx
    ) {
      return false;
    }
  }
  return true;
}

function parseCssPx(value: string): number {
  const parsed = Number.parseFloat(value);
  return Number.isFinite(parsed) ? parsed : 0;
}

function defaultMarginTopPx(nodeTypeName: string): number {
  if (nodeTypeName === "bulletList" || nodeTypeName === "orderedList") {
    return 5.33;
  }
  if (nodeTypeName === "table") {
    return 10.67;
  }
  return 0;
}

function defaultMarginBottomPx(nodeTypeName: string): number {
  if (nodeTypeName === "sectionBreak") {
    return 0;
  }
  return DEFAULT_BLOCK_MARGIN_BOTTOM_PX;
}

function measureBlockBoxHeightPx(
  el: HTMLElement,
  nodeTypeName: string,
): number {
  const mockAttr = el.dataset.mockHeightPx;
  if (mockAttr !== undefined) {
    const mockVal = Number.parseFloat(mockAttr);
    if (Number.isFinite(mockVal) && mockVal > 0) {
      return mockVal;
    }
  }

  // Fast direct layout read (unscaled CSS layout pixels under native CSS zoom); zero getComputedStyle calls
  if (el.offsetHeight > 0) {
    return el.offsetHeight;
  }

  // Headless jsdom fallback: derive deterministic heights from explicit image dimensions or node type
  let maxImgHeightPx = 0;
  const imgs = el.querySelectorAll<HTMLImageElement>(
    "img:not(.ProseMirror-separator)",
  );
  imgs.forEach((img) => {
    const mockImg = Number.parseFloat(img.dataset.mockHeightPx ?? "0");
    const twipsAttr = Number.parseFloat(
      img.getAttribute("data-height-twips") ?? "0",
    );
    const heightAttr = Number.parseFloat(img.getAttribute("height") ?? "0");
    const styleHeight = Number.parseFloat(img.style.height || "0");
    const candidate = Math.max(
      Number.isFinite(mockImg) ? mockImg : 0,
      Number.isFinite(twipsAttr) && twipsAttr > 0 ? twipsAttr / 15 : 0,
      Number.isFinite(heightAttr) && heightAttr > 0 ? heightAttr : 0,
      Number.isFinite(styleHeight) && styleHeight > 0 ? styleHeight : 0,
    );
    if (candidate > maxImgHeightPx) {
      maxImgHeightPx = candidate;
    }
  });
  if (maxImgHeightPx > 0) {
    return maxImgHeightPx;
  }

  if (nodeTypeName === "table") {
    return Math.max(1, el.querySelectorAll("tr").length) * 32;
  }
  if (nodeTypeName === "bulletList" || nodeTypeName === "orderedList") {
    return Math.max(1, el.querySelectorAll("li").length) * 28;
  }
  if (nodeTypeName === "sectionBreak") {
    return 0;
  }
  if (nodeTypeName === "heading") {
    return 32;
  }
  return 24;
}

interface RawBlockGeometry {
  boxHeightPx: number;
  marginTopPx: number;
  marginBottomPx: number;
}

function measureRawBlockGeometryFast(
  el: HTMLElement,
  nodeTypeName: string,
): RawBlockGeometry {
  const inlineTop = el.style.marginTop;
  const inlineBottom = el.style.marginBottom;

  const marginTopPx = inlineTop
    ? parseCssPx(inlineTop)
    : defaultMarginTopPx(nodeTypeName);
  const marginBottomPx = inlineBottom
    ? parseCssPx(inlineBottom)
    : defaultMarginBottomPx(nodeTypeName);

  const boxHeightPx = measureBlockBoxHeightPx(el, nodeTypeName);
  return { boxHeightPx, marginTopPx, marginBottomPx };
}

function computeFootprintPx(
  geom: RawBlockGeometry,
  prevMarginBottomPx: number,
  isFirstOnPage: boolean,
): number {
  const effectiveMarginTop = isFirstOnPage
    ? geom.marginTopPx
    : Math.max(0, geom.marginTopPx - prevMarginBottomPx);
  return geom.boxHeightPx + effectiveMarginTop + geom.marginBottomPx;
}

function formatPx(px: number): string {
  return `${Math.max(0, Number(px.toFixed(2)))}px`;
}

function buildPageBreakSpacerDOM(params: {
  endingPage: number;
  startingPage: number;
  fillerHeightPx: number;
  marginBottomPx: number;
  marginTopPx: number;
  pageSetup: PageSetup;
}): HTMLElement {
  const {
    endingPage,
    startingPage,
    fillerHeightPx,
    marginBottomPx,
    marginTopPx,
    pageSetup,
  } = params;
  const dir = resolveHeaderFooterDir(pageSetup);
  const effectiveNumFormat = resolveEffectivePageNumberFormat(pageSetup);
  const headerText = pageSetup.headerText?.trim() ?? "";
  const footerText = pageSetup.footerText?.trim() ?? "";
  const showPageNumbers = Boolean(pageSetup.showPageNumbers);

  const totalSpacerHeightPx =
    Math.max(0, fillerHeightPx) +
    marginBottomPx +
    PAGE_DESK_GAP_PX +
    marginTopPx;

  const wrapper = document.createElement("div");
  wrapper.className = "kaghaz-page-break-spacer";
  wrapper.style.height = formatPx(totalSpacerHeightPx);
  wrapper.setAttribute("contenteditable", "false");
  wrapper.setAttribute("data-testid", "kaghaz-page-break-spacer");
  wrapper.setAttribute("data-ending-page", String(endingPage));
  wrapper.setAttribute("data-starting-page", String(startingPage));

  const filler = document.createElement("div");
  filler.className = "kaghaz-page-break-filler";
  filler.style.height = formatPx(fillerHeightPx);
  filler.setAttribute("aria-hidden", "true");
  wrapper.appendChild(filler);

  const footerZone = document.createElement("div");
  footerZone.className =
    "kaghaz-page-footer-zone kaghaz-page-footer-zone--break";
  footerZone.setAttribute("dir", dir);
  footerZone.setAttribute("data-testid", `page-footer-${endingPage}`);
  footerZone.style.height = formatPx(marginBottomPx);

  const footerTextSpan = document.createElement("span");
  footerTextSpan.className = "kaghaz-hf-text";
  footerTextSpan.textContent = footerText;
  footerZone.appendChild(footerTextSpan);

  if (showPageNumbers) {
    const pageNumSpan = document.createElement("span");
    pageNumSpan.className = "kaghaz-hf-page-number";
    pageNumSpan.setAttribute("data-testid", `page-number-${endingPage}`);
    pageNumSpan.textContent = formatPageNumber(endingPage, effectiveNumFormat);
    footerZone.appendChild(pageNumSpan);
  }
  wrapper.appendChild(footerZone);

  const deskGap = document.createElement("div");
  deskGap.className = "kaghaz-page-desk-gap";
  deskGap.setAttribute("aria-hidden", "true");
  deskGap.style.height = `${PAGE_DESK_GAP_PX}px`;
  wrapper.appendChild(deskGap);

  const headerZone = document.createElement("div");
  headerZone.className =
    "kaghaz-page-header-zone kaghaz-page-header-zone--break";
  headerZone.setAttribute("dir", dir);
  headerZone.setAttribute("data-testid", `page-header-${startingPage}`);
  headerZone.style.height = formatPx(marginTopPx);

  const headerTextSpan = document.createElement("span");
  headerTextSpan.className = "kaghaz-hf-text";
  headerTextSpan.textContent = headerText;
  headerZone.appendChild(headerTextSpan);
  wrapper.appendChild(headerZone);

  return wrapper;
}

interface ActiveMeasureJob {
  doc: PmNode;
  totalBlocks: number;
  nextIndex: number;
  nextOffset: number;
  currentPage: number;
  usedHeightPx: number;
  prevMarginBottomPx: number;
  contentHeightPx: number;
  marginTopPx: number;
  marginBottomPx: number;
  pageSetup: PageSetup;
  renderKey: string;
  breaks: PageBreakSpec[];
}

function computePageSetupRenderKey(pageSetup: PageSetup): string {
  const contentHeightPx = Math.max(
    120,
    twipsToPx(
      pageSetup.heightTwips -
        pageSetup.margins.topTwips -
        pageSetup.margins.bottomTwips,
    ),
  );
  const marginTopPx = Math.max(24, twipsToPx(pageSetup.margins.topTwips));
  const marginBottomPx = Math.max(24, twipsToPx(pageSetup.margins.bottomTwips));
  return [
    pageSetup.headerText ?? "",
    pageSetup.footerText ?? "",
    pageSetup.showPageNumbers ? "1" : "0",
    resolveEffectivePageNumberFormat(pageSetup),
    pageSetup.defaultDirection,
    String(Math.round(twipsToPx(pageSetup.widthTwips))),
    String(Math.round(twipsToPx(pageSetup.margins.leftTwips))),
    String(Math.round(twipsToPx(pageSetup.margins.rightTwips))),
    String(Math.round(contentHeightPx)),
    String(Math.round(marginTopPx)),
    String(Math.round(marginBottomPx)),
  ].join("|");
}

function createMeasureJob(
  view: EditorView,
  storage: PaginationStorage,
): ActiveMeasureJob {
  const { pageSetup } = storage;
  const contentHeightPx = Math.max(
    120,
    twipsToPx(
      pageSetup.heightTwips -
        pageSetup.margins.topTwips -
        pageSetup.margins.bottomTwips,
    ),
  );
  const marginTopPx = Math.max(24, twipsToPx(pageSetup.margins.topTwips));
  const marginBottomPx = Math.max(24, twipsToPx(pageSetup.margins.bottomTwips));
  const renderKey = computePageSetupRenderKey(pageSetup);

  return {
    doc: view.state.doc,
    totalBlocks: view.state.doc.childCount,
    nextIndex: 0,
    nextOffset: 0,
    currentPage: 1,
    usedHeightPx: 0,
    prevMarginBottomPx: 0,
    contentHeightPx,
    marginTopPx,
    marginBottomPx,
    pageSetup,
    renderKey,
    breaks: [],
  };
}

function buildDecorationsForJob(job: ActiveMeasureJob): DecorationSet {
  if (job.breaks.length === 0) {
    return DecorationSet.empty;
  }
  const decorations = job.breaks.map((brk) => {
    const endingPage = brk.pageNum - 1;
    const startingPage = brk.pageNum;
    return Decoration.widget(
      brk.pos,
      () =>
        buildPageBreakSpacerDOM({
          endingPage,
          startingPage,
          fillerHeightPx: brk.fillerPx,
          marginBottomPx: job.marginBottomPx,
          marginTopPx: job.marginTopPx,
          pageSetup: job.pageSetup,
        }),
      {
        side: -1,
        key: `kaghaz-break-${endingPage}-${brk.pos}`,
      },
    );
  });
  return DecorationSet.create(job.doc, decorations);
}

export const PaginationExtension = Extension.create<
  PaginationOptions,
  PaginationStorage
>({
  name: "kaghazPagination",

  addOptions() {
    return {
      pageSetup: undefined,
      zoomScale: 1,
      onMetricsChange: undefined,
      onProgress: undefined,
    };
  },

  addStorage(): PaginationStorage {
    return {
      pageSetup: this.options.pageSetup ?? createDefaultPageSetup(),
      zoomScale: this.options.zoomScale ?? 1,
      onMetricsChange: this.options.onMetricsChange,
      onProgress: this.options.onProgress,
      metrics: {
        totalPages: 1,
        lastPageUsedHeightPx: 0,
        breakCount: 0,
      },
      dispatchCount: 0,
    };
  },

  addProseMirrorPlugins() {
    const storage = this.storage;

    return [
      new Plugin<PaginationPluginState>({
        key: paginationPluginKey,

        state: {
          init: (): PaginationPluginState => ({
            decorations: DecorationSet.empty,
            breaks: [],
            renderKey: "",
            remeasureNonce: 0,
            lastTxWasPagination: false,
          }),
          apply(tr, prev) {
            const meta = tr.getMeta(paginationPluginKey) as
              | PaginationMetaPayload
              | undefined;
            if (meta?.decorations) {
              return {
                decorations: meta.decorations,
                breaks: meta.breaks ?? prev.breaks,
                renderKey: meta.renderKey ?? prev.renderKey,
                remeasureNonce: prev.remeasureNonce,
                lastTxWasPagination: true,
              };
            }
            if (meta?.remeasure) {
              return {
                decorations: tr.docChanged
                  ? prev.decorations.map(tr.mapping, tr.doc)
                  : prev.decorations,
                breaks: prev.breaks,
                renderKey: prev.renderKey,
                remeasureNonce: prev.remeasureNonce + 1,
                lastTxWasPagination: false,
              };
            }
            if (tr.docChanged) {
              return {
                decorations: prev.decorations.map(tr.mapping, tr.doc),
                breaks: prev.breaks,
                renderKey: prev.renderKey,
                remeasureNonce: prev.remeasureNonce,
                lastTxWasPagination: false,
              };
            }
            if (prev.lastTxWasPagination) {
              return {
                ...prev,
                lastTxWasPagination: false,
              };
            }
            return prev;
          },
        },

        props: {
          decorations(state) {
            return (
              paginationPluginKey.getState(state)?.decorations ??
              DecorationSet.empty
            );
          },
        },

        view(editorView) {
          let destroyed = false;
          let isApplyingTx = false;
          let debounceTimerId: ReturnType<typeof setTimeout> | null = null;
          let rafId: number | null = null;
          let activeJob: ActiveMeasureJob | null = null;
          let lastMetrics: PaginationMetrics | null = null;
          let lastMeasuredDoc: PmNode | null = null;
          let lastMeasuredRenderKey = "";
          let lastZoomScale = storage.zoomScale;

          const cancelScheduled = () => {
            if (debounceTimerId !== null) {
              clearTimeout(debounceTimerId);
              debounceTimerId = null;
            }
            if (rafId !== null && typeof cancelAnimationFrame === "function") {
              cancelAnimationFrame(rafId);
              rafId = null;
            }
            activeJob = null;
          };

          const enqueueSliceFrame = () => {
            if (destroyed || rafId !== null) {
              return;
            }
            if (typeof requestAnimationFrame === "function") {
              rafId = requestAnimationFrame(processNextSlice);
            } else {
              processNextSlice();
            }
          };

          const finalizeJob = (job: ActiveMeasureJob) => {
            activeJob = null;
            if (
              destroyed ||
              !editorView.dom ||
              !editorView.dom.isConnected ||
              editorView.state.doc !== job.doc
            ) {
              return;
            }

            const metrics: PaginationMetrics = {
              totalPages: Math.max(
                1,
                Math.min(PAGINATION_MAX_PAGES, job.currentPage),
              ),
              lastPageUsedHeightPx: Math.max(0, job.usedHeightPx),
              breakCount: job.breaks.length,
            };

            const metricsChanged =
              lastMetrics === null ||
              lastMetrics.totalPages !== metrics.totalPages ||
              lastMetrics.breakCount !== metrics.breakCount ||
              Math.abs(
                lastMetrics.lastPageUsedHeightPx - metrics.lastPageUsedHeightPx,
              ) > PAGINATION_FILLER_TOLERANCE_PX;

            if (metricsChanged) {
              lastMetrics = metrics;
              storage.metrics = metrics;
              storage.onMetricsChange?.(metrics);
            }

            const currentPluginState = paginationPluginKey.getState(
              editorView.state,
            );
            const unchanged =
              currentPluginState !== undefined &&
              currentPluginState.renderKey === job.renderKey &&
              breaksMatchWithTolerance(
                currentPluginState.breaks,
                job.breaks,
                PAGINATION_FILLER_TOLERANCE_PX,
              );

            storage.onProgress?.({
              scannedBlocks: job.totalBlocks,
              totalBlocks: job.totalBlocks,
              currentPage: metrics.totalPages,
              done: true,
            });

            lastMeasuredDoc = job.doc;
            lastMeasuredRenderKey = job.renderKey;

            if (unchanged) {
              return;
            }

            isApplyingTx = true;
            try {
              const decorations = buildDecorationsForJob(job);
              storage.dispatchCount += 1;
              const tr = editorView.state.tr
                .setMeta(paginationPluginKey, {
                  decorations,
                  breaks: job.breaks,
                  renderKey: job.renderKey,
                } satisfies PaginationMetaPayload)
                .setMeta("addToHistory", false);
              editorView.dispatch(tr);
            } finally {
              isApplyingTx = false;
            }
          };

          const processNextSlice = () => {
            rafId = null;
            const job = activeJob;
            if (
              !job ||
              destroyed ||
              !editorView.dom ||
              !editorView.dom.isConnected ||
              editorView.state.doc !== job.doc
            ) {
              activeJob = null;
              return;
            }

            const sliceEnd = Math.min(
              job.totalBlocks,
              job.nextIndex + PAGINATION_BLOCKS_PER_FRAME,
            );

            for (let i = job.nextIndex; i < sliceEnd; i += 1) {
              const node = job.doc.child(i);
              const offset = job.nextOffset;
              job.nextOffset += node.nodeSize;

              if (job.currentPage >= PAGINATION_MAX_PAGES) {
                continue;
              }

              const dom = editorView.nodeDOM(offset);
              const geom: RawBlockGeometry =
                dom instanceof HTMLElement
                  ? measureRawBlockGeometryFast(dom, node.type.name)
                  : { boxHeightPx: 24, marginTopPx: 0, marginBottomPx: 0 };

              let blockHeightPx = computeFootprintPx(
                geom,
                job.prevMarginBottomPx,
                job.usedHeightPx === 0,
              );

              const explicitBreak =
                i > 0 &&
                (node.type.name === "sectionBreak" ||
                  node.attrs?.pageBreakBefore === true);
              const overflowsPage =
                i > 0 &&
                job.usedHeightPx > 0 &&
                job.usedHeightPx + blockHeightPx > job.contentHeightPx;

              if (
                (explicitBreak || overflowsPage) &&
                job.currentPage < PAGINATION_MAX_PAGES
              ) {
                const fillerHeightPx = Math.max(
                  0,
                  job.contentHeightPx - job.usedHeightPx,
                );
                const startingPage = job.currentPage + 1;

                job.breaks.push({
                  pos: offset,
                  fillerPx: fillerHeightPx,
                  pageNum: startingPage,
                });

                job.currentPage = startingPage;
                job.usedHeightPx = 0;
                job.prevMarginBottomPx = 0;

                blockHeightPx = computeFootprintPx(geom, 0, true);
              }

              job.usedHeightPx += blockHeightPx;
              job.prevMarginBottomPx = geom.marginBottomPx;

              if (job.usedHeightPx > job.contentHeightPx) {
                const extraPages = Math.floor(
                  (job.usedHeightPx - 0.5) / job.contentHeightPx,
                );
                if (extraPages > 0) {
                  job.currentPage = Math.min(
                    PAGINATION_MAX_PAGES,
                    job.currentPage + extraPages,
                  );
                  job.usedHeightPx -= extraPages * job.contentHeightPx;
                }
              }
            }

            job.nextIndex = sliceEnd;

            if (job.nextIndex < job.totalBlocks) {
              storage.onProgress?.({
                scannedBlocks: job.nextIndex,
                totalBlocks: job.totalBlocks,
                currentPage: job.currentPage,
                done: false,
              });
              enqueueSliceFrame();
            } else {
              finalizeJob(job);
            }
          };

          const startMeasurementJob = () => {
            if (
              destroyed ||
              isApplyingTx ||
              !editorView.dom ||
              !editorView.dom.isConnected
            ) {
              return;
            }
            activeJob = createMeasureJob(editorView, storage);
            processNextSlice();
          };

          const scheduleDebouncedMeasure = (delayMs: number) => {
            if (destroyed || isApplyingTx) {
              return;
            }
            cancelScheduled();
            if (delayMs <= 0) {
              if (typeof requestAnimationFrame === "function") {
                rafId = requestAnimationFrame(() => {
                  rafId = null;
                  startMeasurementJob();
                });
              } else {
                startMeasurementJob();
              }
              return;
            }
            debounceTimerId = setTimeout(() => {
              debounceTimerId = null;
              startMeasurementJob();
            }, delayMs);
          };

          const handleImageEvent = (event: Event) => {
            const target = event.target as HTMLElement | null;
            if (
              target?.tagName !== "IMG" ||
              target.classList.contains("ProseMirror-separator")
            ) {
              return;
            }
            // Explicit twips/HTML height already reserved exact image layout space prior to decode
            if (
              target.hasAttribute("data-height-twips") ||
              target.hasAttribute("height")
            ) {
              return;
            }
            scheduleDebouncedMeasure(PAGINATION_IMAGE_DEBOUNCE_MS);
          };

          const handleWindowResize = () => {
            scheduleDebouncedMeasure(PAGINATION_DOC_DEBOUNCE_MS);
          };

          editorView.dom.addEventListener("load", handleImageEvent, true);
          editorView.dom.addEventListener("error", handleImageEvent, true);
          window.addEventListener("resize", handleWindowResize, {
            passive: true,
          });

          // Initial measurement after mount
          scheduleDebouncedMeasure(0);

          return {
            update(updatedView, prevState) {
              if (destroyed || isApplyingTx) {
                return;
              }
              const currentPluginState = paginationPluginKey.getState(
                updatedView.state,
              );
              // Never re-measure in response to our own pagination decoration transaction
              if (currentPluginState?.lastTxWasPagination) {
                return;
              }

              const docChanged = !updatedView.state.doc.eq(prevState.doc);
              if (docChanged) {
                scheduleDebouncedMeasure(PAGINATION_DOC_DEBOUNCE_MS);
                return;
              }

              const prevPluginState = paginationPluginKey.getState(prevState);
              if (
                currentPluginState &&
                prevPluginState &&
                currentPluginState.remeasureNonce !==
                  prevPluginState.remeasureNonce
              ) {
                const nextRenderKey = computePageSetupRenderKey(
                  storage.pageSetup,
                );
                const zoomChanged = storage.zoomScale !== lastZoomScale;
                lastZoomScale = storage.zoomScale;

                // Pagination is zoom-invariant under native CSS zoom (offsetHeight stays
                // in unscaled CSS layout pixels). Skip redundant re-measure passes when
                // only zoomScale changed and doc + pageSetup are unchanged.
                const alreadyMeasured =
                  updatedView.state.doc === lastMeasuredDoc &&
                  nextRenderKey === lastMeasuredRenderKey;
                const alreadyMeasuringSame =
                  activeJob !== null &&
                  activeJob.doc === updatedView.state.doc &&
                  activeJob.renderKey === nextRenderKey;
                if (zoomChanged && (alreadyMeasured || alreadyMeasuringSame)) {
                  return;
                }

                scheduleDebouncedMeasure(PAGINATION_REMEASURE_DEBOUNCE_MS);
              }
            },
            destroy() {
              destroyed = true;
              cancelScheduled();
              editorView.dom.removeEventListener("load", handleImageEvent, true);
              editorView.dom.removeEventListener("error", handleImageEvent, true);
              window.removeEventListener("resize", handleWindowResize);
            },
          };
        },
      }),
    ];
  },
});
