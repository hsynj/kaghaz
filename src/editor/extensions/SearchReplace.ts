import { Extension } from "@tiptap/core";
import type { Node as ProseMirrorNode } from "@tiptap/pm/model";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";

export interface SearchMatch {
  from: number;
  to: number;
}

export interface SearchReplacePluginState {
  query: string;
  replaceText: string;
  caseSensitive: boolean;
  normalizePersian: boolean;
  matches: SearchMatch[];
  activeIndex: number;
  decorations: DecorationSet;
}

export interface SetSearchQueryOptions {
  caseSensitive?: boolean;
  normalizePersian?: boolean;
  replaceText?: string;
}

type SearchMeta =
  | {
      type: "setQuery";
      query: string;
      caseSensitive?: boolean;
      normalizePersian?: boolean;
      replaceText?: string;
    }
  | {
      type: "setReplaceText";
      replaceText: string;
    }
  | {
      type: "setActiveIndex";
      activeIndex: number;
    }
  | {
      type: "afterReplaceCurrent";
      previousIndex: number;
      replaceText: string;
    }
  | {
      type: "afterReplaceAll";
      replaceText: string;
    }
  | {
      type: "clear";
    };

export const MAX_RENDERED_DECORATIONS = 2000;

export const searchReplacePluginKey = new PluginKey<SearchReplacePluginState>(
  "kaghazSearchReplace",
);

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    kaghazSearchReplace: {
      setSearchQuery: (
        query: string,
        options?: SetSearchQueryOptions,
      ) => ReturnType;
      setReplaceText: (replaceText: string) => ReturnType;
      nextMatch: () => ReturnType;
      prevMatch: () => ReturnType;
      replaceCurrent: (replaceText?: string) => ReturnType;
      replaceAll: (replaceText?: string) => ReturnType;
      clearSearch: () => ReturnType;
    };
  }
}

/**
 * Normalizes Arabic Yeh/Alef Maksura (`ي`, `ى`) and Kaf (`ك`) to Persian
 * equivalents (`ی`, `ک`). Every substitution is strictly 1-to-1 in UTF-16
 * code units, preserving exact character offsets.
 */
export function normalizePersianChars(text: string): string {
  return text.replace(/[\u064A\u0649]/g, "\u06CC").replace(/\u0643/g, "\u06A9");
}

function normalizeForSearch(
  text: string,
  caseSensitive: boolean,
  normalizePersian: boolean,
): string {
  let result = normalizePersian ? normalizePersianChars(text) : text;
  if (!caseSensitive) {
    result = result.toLowerCase();
  }
  return result;
}

interface TextSegment {
  strStart: number;
  docPos: number;
  length: number;
}

function mapOffsetToDocPos(segments: TextSegment[], offset: number): number {
  let low = 0;
  let high = segments.length - 1;
  while (low <= high) {
    const mid = (low + high) >>> 1;
    const seg = segments[mid];
    if (offset < seg.strStart) {
      high = mid - 1;
    } else if (offset >= seg.strStart + seg.length) {
      low = mid + 1;
    } else {
      return seg.docPos + (offset - seg.strStart);
    }
  }
  return -1;
}

/**
 * Finds all non-overlapping matches of `query` in `doc` while preserving exact
 * ProseMirror document positions (`from`, `to`), even across inline mark runs.
 */
export function findSearchMatches(
  doc: ProseMirrorNode,
  query: string,
  caseSensitive: boolean,
  normalizePersian: boolean,
): SearchMatch[] {
  if (!query) {
    return [];
  }

  const normalizedQuery = normalizeForSearch(
    query,
    caseSensitive,
    normalizePersian,
  );
  if (!normalizedQuery) {
    return [];
  }

  const queryLen = normalizedQuery.length;
  const matches: SearchMatch[] = [];

  doc.descendants((node, pos) => {
    if (!node.isTextblock) {
      return true;
    }

    if (node.content.size === 0) {
      return false;
    }

    const segments: TextSegment[] = [];
    let rawText = "";

    node.forEach((child, offset) => {
      const childDocPos = pos + 1 + offset;
      if (child.isText && child.text) {
        segments.push({
          strStart: rawText.length,
          docPos: childDocPos,
          length: child.text.length,
        });
        rawText += child.text;
      } else {
        // Prevent matches from bridging across non-text inline nodes (e.g. hardBreak, image, tab)
        rawText += "\uFFFC";
      }
    });

    if (segments.length === 0) {
      return false;
    }

    const normalizedText = normalizeForSearch(
      rawText,
      caseSensitive,
      normalizePersian,
    );

    if (normalizedText.length === rawText.length) {
      let searchFrom = 0;
      while (searchFrom <= normalizedText.length - queryLen) {
        const idx = normalizedText.indexOf(normalizedQuery, searchFrom);
        if (idx === -1) {
          break;
        }
        const from = mapOffsetToDocPos(segments, idx);
        const lastCharDocPos = mapOffsetToDocPos(segments, idx + queryLen - 1);
        if (from !== -1 && lastCharDocPos !== -1) {
          matches.push({ from, to: lastCharDocPos + 1 });
        }
        searchFrom = idx + queryLen;
      }
    } else {
      // Rare Unicode fallback (e.g. U+0130 whose lowercase expands to 2 code units):
      // build an exact normalized-index -> raw-index map for this textblock only.
      const normToRaw: number[] = [];
      let slowNormalized = "";
      for (let i = 0; i < rawText.length; i += 1) {
        const chunk = normalizeForSearch(
          rawText[i],
          caseSensitive,
          normalizePersian,
        );
        for (let j = 0; j < chunk.length; j += 1) {
          normToRaw.push(i);
        }
        slowNormalized += chunk;
      }

      let searchFrom = 0;
      while (searchFrom <= slowNormalized.length - queryLen) {
        const idx = slowNormalized.indexOf(normalizedQuery, searchFrom);
        if (idx === -1) {
          break;
        }
        const rawStart = normToRaw[idx];
        const rawLast = normToRaw[idx + queryLen - 1];
        const from = mapOffsetToDocPos(segments, rawStart);
        const lastCharDocPos = mapOffsetToDocPos(segments, rawLast);
        if (from !== -1 && lastCharDocPos !== -1) {
          matches.push({ from, to: lastCharDocPos + 1 });
        }
        searchFrom = idx + queryLen;
      }
    }

    return false;
  });

  return matches;
}

/**
 * Builds inline match decorations capped at `MAX_RENDERED_DECORATIONS` (2000)
 * around `activeIndex` so 300+ page documents remain responsive in WebKitGTK.
 */
export function buildSearchDecorations(
  doc: ProseMirrorNode,
  matches: SearchMatch[],
  activeIndex: number,
  maxDecorations: number = MAX_RENDERED_DECORATIONS,
): DecorationSet {
  if (matches.length === 0) {
    return DecorationSet.empty;
  }

  let start = 0;
  let end = matches.length;

  if (matches.length > maxDecorations) {
    const half = Math.floor(maxDecorations / 2);
    const center = activeIndex >= 0 ? activeIndex : 0;
    start = Math.max(0, center - half);
    end = start + maxDecorations;
    if (end > matches.length) {
      end = matches.length;
      start = Math.max(0, end - maxDecorations);
    }
  }

  const decorations: Decoration[] = [];
  for (let i = start; i < end; i += 1) {
    const match = matches[i];
    const isActive = i === activeIndex;
    decorations.push(
      Decoration.inline(match.from, match.to, {
        class: isActive
          ? "kaghaz-search-match kaghaz-search-match-active"
          : "kaghaz-search-match",
      }),
    );
  }

  return DecorationSet.create(doc, decorations);
}

function createEmptyState(
  prev?: Partial<SearchReplacePluginState>,
): SearchReplacePluginState {
  return {
    query: "",
    replaceText: prev?.replaceText ?? "",
    caseSensitive: prev?.caseSensitive ?? false,
    normalizePersian: prev?.normalizePersian ?? true,
    matches: [],
    activeIndex: -1,
    decorations: DecorationSet.empty,
  };
}

function scrollMatchIntoView(view: EditorView | undefined, pos: number): void {
  if (!view || view.isDestroyed) {
    return;
  }

  try {
    const activeEl = view.dom.querySelector<HTMLElement>(
      ".kaghaz-search-match-active",
    );
    if (activeEl && typeof activeEl.scrollIntoView === "function") {
      activeEl.scrollIntoView({ block: "center", behavior: "smooth" });
      return;
    }

    const domAtPos = view.domAtPos(pos);
    const targetNode = domAtPos.node;
    const element =
      targetNode.nodeType === 1
        ? (targetNode as HTMLElement)
        : targetNode.parentElement;
    if (element && typeof element.scrollIntoView === "function") {
      element.scrollIntoView({ block: "center", behavior: "smooth" });
    }
  } catch {
    // Ignore DOM scroll errors in non-layout / headless environments (e.g. jsdom)
  }
}

export const SearchReplaceExtension = Extension.create({
  name: "kaghazSearchReplace",

  addCommands() {
    return {
      setSearchQuery:
        (query: string, options?: SetSearchQueryOptions) =>
        ({ state, dispatch }) => {
          if (dispatch) {
            const tr = state.tr
              .setMeta(searchReplacePluginKey, {
                type: "setQuery",
                query,
                caseSensitive: options?.caseSensitive,
                normalizePersian: options?.normalizePersian,
                replaceText: options?.replaceText,
              } satisfies SearchMeta)
              .setMeta("addToHistory", false);
            dispatch(tr);
          }
          return true;
        },

      setReplaceText:
        (replaceText: string) =>
        ({ state, dispatch }) => {
          if (dispatch) {
            const tr = state.tr
              .setMeta(searchReplacePluginKey, {
                type: "setReplaceText",
                replaceText,
              } satisfies SearchMeta)
              .setMeta("addToHistory", false);
            dispatch(tr);
          }
          return true;
        },

      nextMatch:
        () =>
        ({ state, dispatch, view }) => {
          const pluginState = searchReplacePluginKey.getState(state);
          if (!pluginState || pluginState.matches.length === 0) {
            return false;
          }

          const nextIndex =
            pluginState.activeIndex < 0
              ? 0
              : (pluginState.activeIndex + 1) % pluginState.matches.length;

          if (dispatch) {
            const tr = state.tr
              .setMeta(searchReplacePluginKey, {
                type: "setActiveIndex",
                activeIndex: nextIndex,
              } satisfies SearchMeta)
              .setMeta("addToHistory", false);
            dispatch(tr);
            scrollMatchIntoView(view, pluginState.matches[nextIndex].from);
          }
          return true;
        },

      prevMatch:
        () =>
        ({ state, dispatch, view }) => {
          const pluginState = searchReplacePluginKey.getState(state);
          if (!pluginState || pluginState.matches.length === 0) {
            return false;
          }

          const prevIndex =
            pluginState.activeIndex <= 0
              ? pluginState.matches.length - 1
              : pluginState.activeIndex - 1;

          if (dispatch) {
            const tr = state.tr
              .setMeta(searchReplacePluginKey, {
                type: "setActiveIndex",
                activeIndex: prevIndex,
              } satisfies SearchMeta)
              .setMeta("addToHistory", false);
            dispatch(tr);
            scrollMatchIntoView(view, pluginState.matches[prevIndex].from);
          }
          return true;
        },

      replaceCurrent:
        (overrideReplaceText?: string) =>
        ({ state, dispatch, view }) => {
          const pluginState = searchReplacePluginKey.getState(state);
          if (!pluginState || pluginState.matches.length === 0) {
            return false;
          }

          const idx =
            pluginState.activeIndex >= 0 &&
            pluginState.activeIndex < pluginState.matches.length
              ? pluginState.activeIndex
              : 0;
          const match = pluginState.matches[idx];
          const text = overrideReplaceText ?? pluginState.replaceText;

          if (dispatch) {
            const tr = state.tr;
            if (text.length > 0) {
              tr.insertText(text, match.from, match.to);
            } else {
              tr.delete(match.from, match.to);
            }
            tr.setMeta(searchReplacePluginKey, {
              type: "afterReplaceCurrent",
              previousIndex: idx,
              replaceText: text,
            } satisfies SearchMeta);
            dispatch(tr);

            const updated = searchReplacePluginKey.getState(view.state);
            if (
              updated &&
              updated.activeIndex >= 0 &&
              updated.matches[updated.activeIndex]
            ) {
              scrollMatchIntoView(
                view,
                updated.matches[updated.activeIndex].from,
              );
            }
          }
          return true;
        },

      replaceAll:
        (overrideReplaceText?: string) =>
        ({ state, dispatch }) => {
          const pluginState = searchReplacePluginKey.getState(state);
          if (!pluginState || pluginState.matches.length === 0) {
            return false;
          }

          const text = overrideReplaceText ?? pluginState.replaceText;

          if (dispatch) {
            const tr = state.tr;
            for (let i = pluginState.matches.length - 1; i >= 0; i -= 1) {
              const match = pluginState.matches[i];
              if (text.length > 0) {
                tr.insertText(text, match.from, match.to);
              } else {
                tr.delete(match.from, match.to);
              }
            }
            tr.setMeta(searchReplacePluginKey, {
              type: "afterReplaceAll",
              replaceText: text,
            } satisfies SearchMeta);
            dispatch(tr);
          }
          return true;
        },

      clearSearch:
        () =>
        ({ state, dispatch }) => {
          if (dispatch) {
            const tr = state.tr
              .setMeta(searchReplacePluginKey, {
                type: "clear",
              } satisfies SearchMeta)
              .setMeta("addToHistory", false);
            dispatch(tr);
          }
          return true;
        },
    };
  },

  addProseMirrorPlugins() {
    return [
      new Plugin<SearchReplacePluginState>({
        key: searchReplacePluginKey,
        state: {
          init() {
            return createEmptyState();
          },
          apply(tr, prev) {
            const meta = tr.getMeta(searchReplacePluginKey) as
              | SearchMeta
              | undefined;

            if (meta) {
              switch (meta.type) {
                case "clear":
                  return createEmptyState(prev);

                case "setReplaceText":
                  return {
                    ...prev,
                    replaceText: meta.replaceText,
                  };

                case "setActiveIndex": {
                  const clamped =
                    prev.matches.length === 0
                      ? -1
                      : Math.max(
                          0,
                          Math.min(meta.activeIndex, prev.matches.length - 1),
                        );
                  return {
                    ...prev,
                    activeIndex: clamped,
                    decorations: buildSearchDecorations(
                      tr.doc,
                      prev.matches,
                      clamped,
                    ),
                  };
                }

                case "setQuery": {
                  const query = meta.query;
                  const caseSensitive =
                    meta.caseSensitive ?? prev.caseSensitive;
                  const normalizePersian =
                    meta.normalizePersian ?? prev.normalizePersian;
                  const replaceText = meta.replaceText ?? prev.replaceText;

                  if (!query) {
                    return {
                      query: "",
                      replaceText,
                      caseSensitive,
                      normalizePersian,
                      matches: [],
                      activeIndex: -1,
                      decorations: DecorationSet.empty,
                    };
                  }

                  const matches = findSearchMatches(
                    tr.doc,
                    query,
                    caseSensitive,
                    normalizePersian,
                  );
                  const activeIndex = matches.length > 0 ? 0 : -1;
                  return {
                    query,
                    replaceText,
                    caseSensitive,
                    normalizePersian,
                    matches,
                    activeIndex,
                    decorations: buildSearchDecorations(
                      tr.doc,
                      matches,
                      activeIndex,
                    ),
                  };
                }

                case "afterReplaceCurrent": {
                  const matches = findSearchMatches(
                    tr.doc,
                    prev.query,
                    prev.caseSensitive,
                    prev.normalizePersian,
                  );
                  const activeIndex =
                    matches.length === 0
                      ? -1
                      : Math.min(meta.previousIndex, matches.length - 1);
                  return {
                    ...prev,
                    replaceText: meta.replaceText,
                    matches,
                    activeIndex,
                    decorations: buildSearchDecorations(
                      tr.doc,
                      matches,
                      activeIndex,
                    ),
                  };
                }

                case "afterReplaceAll": {
                  const matches = findSearchMatches(
                    tr.doc,
                    prev.query,
                    prev.caseSensitive,
                    prev.normalizePersian,
                  );
                  const activeIndex = matches.length > 0 ? 0 : -1;
                  return {
                    ...prev,
                    replaceText: meta.replaceText,
                    matches,
                    activeIndex,
                    decorations: buildSearchDecorations(
                      tr.doc,
                      matches,
                      activeIndex,
                    ),
                  };
                }
              }
            }

            if (tr.docChanged && prev.query) {
              const matches = findSearchMatches(
                tr.doc,
                prev.query,
                prev.caseSensitive,
                prev.normalizePersian,
              );
              const activeIndex =
                matches.length === 0
                  ? -1
                  : Math.min(Math.max(0, prev.activeIndex), matches.length - 1);
              return {
                ...prev,
                matches,
                activeIndex,
                decorations: buildSearchDecorations(
                  tr.doc,
                  matches,
                  activeIndex,
                ),
              };
            }

            return prev;
          },
        },
        props: {
          decorations(state) {
            return (
              searchReplacePluginKey.getState(state)?.decorations ??
              DecorationSet.empty
            );
          },
        },
      }),
    ];
  },
});
