import type { Editor } from "@tiptap/react";
import {
  ChevronDown,
  ChevronRight,
  ChevronUp,
  X,
} from "lucide-react";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { searchReplacePluginKey } from "../../editor/extensions";

export interface SearchBarProps {
  editor: Editor | null;
  isOpen: boolean;
  showReplace: boolean;
  /** Optional text pre-filled from editor selection when opening via hotkey. */
  seedQuery?: string;
  /** Incremented on each Ctrl+F / Ctrl+H press to re-focus the Find input. */
  focusToken: number;
  onToggleReplace: () => void;
  onClose: () => void;
}

const FIND_DEBOUNCE_MS = 150;

export function SearchBar({
  editor,
  isOpen,
  showReplace,
  seedQuery,
  focusToken,
  onToggleReplace,
  onClose,
}: SearchBarProps) {
  const [findValue, setFindValue] = useState("");
  const [replaceValue, setReplaceValue] = useState("");
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [matchCount, setMatchCount] = useState(0);
  const [activeIndex, setActiveIndex] = useState(-1);
  const [appliedQuery, setAppliedQuery] = useState("");

  const findInputRef = useRef<HTMLInputElement | null>(null);
  const debounceTimerRef = useRef<number | null>(null);
  const lastHandledTokenRef = useRef<number>(0);

  const cancelPendingDebounce = useCallback(() => {
    if (debounceTimerRef.current !== null) {
      window.clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }
  }, []);

  const syncFromEditor = useCallback(() => {
    if (!editor || editor.isDestroyed) {
      setMatchCount(0);
      setActiveIndex(-1);
      setAppliedQuery("");
      return;
    }
    const pluginState = searchReplacePluginKey.getState(editor.state);
    if (!pluginState) {
      setMatchCount(0);
      setActiveIndex(-1);
      setAppliedQuery("");
      return;
    }
    setMatchCount(pluginState.matches.length);
    setActiveIndex(pluginState.activeIndex);
    setAppliedQuery(pluginState.query);
  }, [editor]);

  const runSearchNow = useCallback(
    (query: string, nextCaseSensitive: boolean) => {
      cancelPendingDebounce();
      if (!editor || editor.isDestroyed) {
        return;
      }
      editor.commands.setSearchQuery(query, {
        caseSensitive: nextCaseSensitive,
        normalizePersian: true,
        replaceText: replaceValue,
      });
    },
    [cancelPendingDebounce, editor, replaceValue],
  );

  // Subscribe to ProseMirror transactions so match count & active index stay live
  useEffect(() => {
    if (!editor || editor.isDestroyed) {
      return;
    }
    syncFromEditor();
    editor.on("transaction", syncFromEditor);
    return () => {
      editor.off("transaction", syncFromEditor);
    };
  }, [editor, syncFromEditor]);

  // Focus & optionally pre-fill when opened or re-triggered via Ctrl+F / Ctrl+H
  useEffect(() => {
    if (!isOpen) {
      cancelPendingDebounce();
      return;
    }

    if (focusToken !== lastHandledTokenRef.current) {
      lastHandledTokenRef.current = focusToken;

      if (seedQuery && seedQuery.length > 0) {
        setFindValue(seedQuery);
        runSearchNow(seedQuery, caseSensitive);
      } else if (findValue.length > 0 && editor && !editor.isDestroyed) {
        const pluginState = searchReplacePluginKey.getState(editor.state);
        if (!pluginState || pluginState.query !== findValue) {
          runSearchNow(findValue, caseSensitive);
        }
      }

      window.requestAnimationFrame(() => {
        findInputRef.current?.focus();
        findInputRef.current?.select();
      });
    }
  }, [
    cancelPendingDebounce,
    caseSensitive,
    editor,
    findValue,
    focusToken,
    isOpen,
    runSearchNow,
    seedQuery,
  ]);

  // Cleanup debounce timer on unmount
  useEffect(() => cancelPendingDebounce, [cancelPendingDebounce]);

  const handleClose = useCallback(() => {
    cancelPendingDebounce();
    if (editor && !editor.isDestroyed) {
      editor.commands.clearSearch();
      editor.commands.focus();
    }
    onClose();
  }, [cancelPendingDebounce, editor, onClose]);

  const handleFindChange = useCallback(
    (nextValue: string) => {
      setFindValue(nextValue);
      cancelPendingDebounce();
      debounceTimerRef.current = window.setTimeout(() => {
        debounceTimerRef.current = null;
        if (!editor || editor.isDestroyed) {
          return;
        }
        editor.commands.setSearchQuery(nextValue, {
          caseSensitive,
          normalizePersian: true,
          replaceText: replaceValue,
        });
      }, FIND_DEBOUNCE_MS);
    },
    [cancelPendingDebounce, caseSensitive, editor, replaceValue],
  );

  const handleReplaceChange = useCallback(
    (nextValue: string) => {
      setReplaceValue(nextValue);
      if (editor && !editor.isDestroyed) {
        editor.commands.setReplaceText(nextValue);
      }
    },
    [editor],
  );

  const handleToggleCaseSensitive = useCallback(() => {
    const next = !caseSensitive;
    setCaseSensitive(next);
    runSearchNow(findValue, next);
  }, [caseSensitive, findValue, runSearchNow]);

  const flushIfPending = useCallback(() => {
    if (debounceTimerRef.current !== null) {
      runSearchNow(findValue, caseSensitive);
    }
  }, [caseSensitive, findValue, runSearchNow]);

  const handleNext = useCallback(() => {
    if (!editor || editor.isDestroyed) return;
    flushIfPending();
    editor.commands.nextMatch();
  }, [editor, flushIfPending]);

  const handlePrev = useCallback(() => {
    if (!editor || editor.isDestroyed) return;
    flushIfPending();
    editor.commands.prevMatch();
  }, [editor, flushIfPending]);

  const handleReplaceCurrent = useCallback(() => {
    if (!editor || editor.isDestroyed) return;
    flushIfPending();
    editor.commands.replaceCurrent(replaceValue);
  }, [editor, flushIfPending, replaceValue]);

  const handleReplaceAll = useCallback(() => {
    if (!editor || editor.isDestroyed) return;
    flushIfPending();
    editor.commands.replaceAll(replaceValue);
  }, [editor, flushIfPending, replaceValue]);

  const handleBarKeyDown = useCallback(
    (event: KeyboardEvent<HTMLDivElement>) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        handleClose();
      }
    },
    [handleClose],
  );

  const handleFindInputKeyDown = useCallback(
    (event: KeyboardEvent<HTMLInputElement>) => {
      if (event.key === "Enter") {
        event.preventDefault();
        event.stopPropagation();
        if (event.shiftKey) {
          handlePrev();
        } else {
          handleNext();
        }
      }
    },
    [handleNext, handlePrev],
  );

  const handleReplaceInputKeyDown = useCallback(
    (event: KeyboardEvent<HTMLInputElement>) => {
      if (event.key === "Enter") {
        event.preventDefault();
        event.stopPropagation();
        if (event.shiftKey) {
          handlePrev();
        } else {
          handleReplaceCurrent();
        }
      }
    },
    [handlePrev, handleReplaceCurrent],
  );

  if (!isOpen) {
    return null;
  }

  const hasQuery = findValue.length > 0 && appliedQuery.length > 0;
  const counterLabel =
    findValue.length === 0
      ? ""
      : hasQuery && matchCount > 0
        ? `${activeIndex + 1} / ${matchCount}`
        : hasQuery
          ? "No results"
          : "";

  const isNoResults = hasQuery && matchCount === 0;
  const canNavigate = matchCount > 0;

  return (
    <div
      role="dialog"
      aria-label="Find and Replace"
      data-testid="search-bar"
      onKeyDown={handleBarKeyDown}
      className="kaghaz-no-print absolute end-5 top-3 z-40 w-[392px] max-w-[calc(100%-2rem)] rounded-lg border border-slate-300 bg-white/95 p-2 shadow-lg backdrop-blur-sm"
    >
      {/* Find Row */}
      <div className="flex items-center gap-1">
        <button
          type="button"
          onClick={onToggleReplace}
          className="flex h-7 w-6 shrink-0 items-center justify-center rounded text-slate-500 hover:bg-slate-100 hover:text-slate-800"
          title={showReplace ? "Hide Replace" : "Show Replace (Ctrl+H)"}
          aria-label={showReplace ? "Hide Replace" : "Show Replace"}
          aria-expanded={showReplace}
          data-testid="search-toggle-replace"
        >
          {showReplace ? (
            <ChevronDown className="h-3.5 w-3.5" />
          ) : (
            <ChevronRight className="h-3.5 w-3.5" />
          )}
        </button>

        <div className="relative flex min-w-0 flex-1 items-center">
          <input
            ref={findInputRef}
            type="text"
            dir="auto"
            value={findValue}
            onChange={(e) => handleFindChange(e.target.value)}
            onKeyDown={handleFindInputKeyDown}
            placeholder="Find..."
            aria-label="Find"
            data-testid="search-find-input"
            className="h-7 w-full rounded border border-slate-300 bg-white px-2 text-xs text-slate-900 placeholder:text-slate-400 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500/30"
          />
        </div>

        <span
          data-testid="search-match-counter"
          className={`min-w-[58px] shrink-0 px-1 text-center font-mono text-[11px] tabular-nums ${
            isNoResults ? "text-rose-600" : "text-slate-500"
          }`}
        >
          {counterLabel}
        </span>

        <button
          type="button"
          onClick={handleToggleCaseSensitive}
          aria-pressed={caseSensitive}
          title="Match Case"
          aria-label="Match Case"
          data-testid="search-case-toggle"
          className={`flex h-7 w-7 shrink-0 items-center justify-center rounded text-[11px] font-semibold transition-colors ${
            caseSensitive
              ? "bg-blue-100 text-blue-700 ring-1 ring-blue-300"
              : "text-slate-600 hover:bg-slate-100 hover:text-slate-900"
          }`}
        >
          Aa
        </button>

        <button
          type="button"
          onClick={handlePrev}
          disabled={!canNavigate}
          title="Previous Match (Shift+Enter)"
          aria-label="Previous Match"
          data-testid="search-prev-button"
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded text-slate-600 hover:bg-slate-100 hover:text-slate-900 disabled:cursor-not-allowed disabled:opacity-40"
        >
          <ChevronUp className="h-4 w-4" />
        </button>

        <button
          type="button"
          onClick={handleNext}
          disabled={!canNavigate}
          title="Next Match (Enter)"
          aria-label="Next Match"
          data-testid="search-next-button"
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded text-slate-600 hover:bg-slate-100 hover:text-slate-900 disabled:cursor-not-allowed disabled:opacity-40"
        >
          <ChevronDown className="h-4 w-4" />
        </button>

        <button
          type="button"
          onClick={handleClose}
          title="Close (Escape)"
          aria-label="Close Find and Replace"
          data-testid="search-close-button"
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded text-slate-500 hover:bg-slate-100 hover:text-slate-900"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      {/* Collapsible Replace Row */}
      {showReplace && (
        <div
          className="mt-1.5 flex items-center gap-1 ps-7"
          data-testid="search-replace-row"
        >
          <input
            type="text"
            dir="auto"
            value={replaceValue}
            onChange={(e) => handleReplaceChange(e.target.value)}
            onKeyDown={handleReplaceInputKeyDown}
            placeholder="Replace..."
            aria-label="Replace"
            data-testid="search-replace-input"
            className="h-7 min-w-0 flex-1 rounded border border-slate-300 bg-white px-2 text-xs text-slate-900 placeholder:text-slate-400 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500/30"
          />

          <button
            type="button"
            onClick={handleReplaceCurrent}
            disabled={!canNavigate}
            data-testid="search-replace-button"
            className="h-7 shrink-0 rounded border border-slate-300 bg-slate-50 px-2 text-[11px] font-medium text-slate-700 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-40"
          >
            Replace
          </button>

          <button
            type="button"
            onClick={handleReplaceAll}
            disabled={!canNavigate}
            data-testid="search-replace-all-button"
            className="h-7 shrink-0 rounded border border-slate-300 bg-slate-50 px-2 text-[11px] font-medium text-slate-700 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-40"
          >
            Replace All
          </button>
        </div>
      )}
    </div>
  );
}

export default SearchBar;
