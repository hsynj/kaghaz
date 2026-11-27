import { create } from "zustand";
import { getPageDimensionsTwips } from "../bridge/units";
import {
  KAGHAZ_SCHEMA_VERSION,
  type DocumentMetadata,
  type KaghazDocument,
  type PageMargins,
  type PageOrientation,
  type PageSetup,
  type PageSizePreset,
  type ParagraphBlock,
  type Section,
  type TextDirection,
} from "../types/ast";
import type { DocumentSession } from "../types/ipc";
import { ZOOM_CONFIG, type RibbonTab } from "../types/ui";

export const DEFAULT_FILE_NAME = "Untitled.docx";

export function createDefaultPageMargins(): PageMargins {
  return {
    topTwips: 1440,
    rightTwips: 1440,
    bottomTwips: 1440,
    leftTwips: 1440,
    headerTwips: 720,
    footerTwips: 720,
  };
}

export function createDefaultPageSetup(
  preset: PageSizePreset = "a4",
  orientation: PageOrientation = "portrait",
  defaultDirection: TextDirection = "auto",
): PageSetup {
  const { widthTwips, heightTwips } = getPageDimensionsTwips(
    preset,
    orientation,
  );
  return {
    preset,
    orientation,
    widthTwips,
    heightTwips,
    margins: createDefaultPageMargins(),
    defaultDirection,
  };
}

export function createEmptyParagraph(
  id = "blk-1",
  direction: TextDirection = "auto",
): ParagraphBlock {
  return {
    type: "paragraph",
    id,
    style: {
      direction,
      alignment: "start",
      spacing: {
        beforeTwips: 0,
        afterTwips: 160,
        line: { mode: "multiple", factor: 1.15 },
      },
      indent: {
        startTwips: 0,
        endTwips: 0,
        firstLineTwips: 0,
      },
    },
    inlines: [],
  };
}

export function createDefaultDocument(
  preset: PageSizePreset = "a4",
  defaultDirection: TextDirection = "auto",
): KaghazDocument {
  const section: Section = {
    id: "sec-1",
    pageSetup: createDefaultPageSetup(preset, "portrait", defaultDirection),
    blocks: [createEmptyParagraph("blk-1", defaultDirection)],
  };

  return {
    schemaVersion: KAGHAZ_SCHEMA_VERSION,
    metadata: {},
    sections: [section],
  };
}

function clampZoomPercent(zoom: number): number {
  if (!Number.isFinite(zoom)) {
    return ZOOM_CONFIG.defaultPercent;
  }
  return Math.min(ZOOM_CONFIG.max, Math.max(ZOOM_CONFIG.min, Math.round(zoom)));
}

function resolveUpdatedPageSetup(
  prev: PageSetup,
  partialOrUpdater: Partial<PageSetup> | ((prev: PageSetup) => PageSetup),
): PageSetup {
  const next =
    typeof partialOrUpdater === "function"
      ? partialOrUpdater(prev)
      : {
          ...prev,
          ...partialOrUpdater,
          margins: partialOrUpdater.margins
            ? { ...prev.margins, ...partialOrUpdater.margins }
            : prev.margins,
        };

  const presetOrOrientationChanged =
    next.preset !== prev.preset || next.orientation !== prev.orientation;

  if (presetOrOrientationChanged && next.preset !== "custom") {
    const dims = getPageDimensionsTwips(next.preset, next.orientation);
    return {
      ...next,
      widthTwips: dims.widthTwips,
      heightTwips: dims.heightTwips,
    };
  }

  return next;
}

function updatePrimarySectionPageSetup(
  document: KaghazDocument,
  partialOrUpdater: Partial<PageSetup> | ((prev: PageSetup) => PageSetup),
): KaghazDocument {
  if (document.sections.length === 0) {
    const baseSetup = createDefaultPageSetup();
    const nextSetup = resolveUpdatedPageSetup(baseSetup, partialOrUpdater);
    return {
      ...document,
      sections: [
        {
          id: "sec-1",
          pageSetup: nextSetup,
          blocks: [createEmptyParagraph("blk-1", nextSetup.defaultDirection)],
        },
      ],
    };
  }

  const [firstSection, ...restSections] = document.sections;
  const updatedSection: Section = {
    ...firstSection,
    pageSetup: resolveUpdatedPageSetup(firstSection.pageSetup, partialOrUpdater),
  };

  return {
    ...document,
    sections: [updatedSection, ...restSections],
  };
}

export interface DocumentStoreState {
  document: KaghazDocument;
  currentPath: string | null;
  fileName: string;
  isDirty: boolean;
  zoomPercent: number;
  activeRibbonTab: RibbonTab;
  activeDirection: TextDirection;

  setDocumentSession: (session: DocumentSession) => void;
  setDirty: (isDirty: boolean) => void;
  setZoomPercent: (zoom: number) => void;
  setActiveRibbonTab: (tab: RibbonTab) => void;
  setActiveDirection: (dir: TextDirection) => void;
  updatePageSetup: (
    partialOrUpdater: Partial<PageSetup> | ((prev: PageSetup) => PageSetup),
  ) => void;
  setPagePreset: (preset: PageSizePreset) => void;
  setPageOrientation: (orientation: PageOrientation) => void;
  setPageMargins: (margins: Partial<PageMargins>) => void;
  setDefaultDirection: (direction: TextDirection) => void;
  updateMetadata: (metadata: Partial<DocumentMetadata>) => void;
}

export const useDocumentStore = create<DocumentStoreState>()((set) => ({
  document: createDefaultDocument(),
  currentPath: null,
  fileName: DEFAULT_FILE_NAME,
  isDirty: false,
  zoomPercent: ZOOM_CONFIG.defaultPercent,
  activeRibbonTab: "home",
  activeDirection: "auto",

  setDocumentSession: (session) =>
    set({
      document: session.document,
      currentPath: session.filePath,
      fileName: session.fileName,
      isDirty: false,
      activeDirection:
        session.document.sections[0]?.pageSetup.defaultDirection ?? "auto",
    }),

  setDirty: (isDirty) => set({ isDirty }),

  setZoomPercent: (zoom) => set({ zoomPercent: clampZoomPercent(zoom) }),

  setActiveRibbonTab: (tab) => set({ activeRibbonTab: tab }),

  setActiveDirection: (dir) => set({ activeDirection: dir }),

  updatePageSetup: (partialOrUpdater) =>
    set((state) => ({
      document: updatePrimarySectionPageSetup(state.document, partialOrUpdater),
      isDirty: true,
    })),

  setPagePreset: (preset) =>
    set((state) => ({
      document: updatePrimarySectionPageSetup(state.document, { preset }),
      isDirty: true,
    })),

  setPageOrientation: (orientation) =>
    set((state) => ({
      document: updatePrimarySectionPageSetup(state.document, (prev) => {
        if (prev.preset === "custom" && prev.orientation !== orientation) {
          return {
            ...prev,
            orientation,
            widthTwips: prev.heightTwips,
            heightTwips: prev.widthTwips,
          };
        }
        return {
          ...prev,
          orientation,
        };
      }),
      isDirty: true,
    })),

  setPageMargins: (margins) =>
    set((state) => ({
      document: updatePrimarySectionPageSetup(state.document, (prev) => ({
        ...prev,
        margins: {
          ...prev.margins,
          ...margins,
        },
      })),
      isDirty: true,
    })),

  setDefaultDirection: (direction) =>
    set((state) => ({
      document: updatePrimarySectionPageSetup(state.document, {
        defaultDirection: direction,
      }),
      activeDirection: direction,
      isDirty: true,
    })),

  updateMetadata: (metadata) =>
    set((state) => ({
      document: {
        ...state.document,
        metadata: {
          ...state.document.metadata,
          ...metadata,
        },
      },
      isDirty: true,
    })),
}));
