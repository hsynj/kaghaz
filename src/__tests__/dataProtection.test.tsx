// @vitest-environment jsdom
import {
  act,
  cleanup,
  fireEvent,
  render,
  waitFor,
} from "@testing-library/react";
import type { CloseRequestedEvent } from "@tauri-apps/api/window";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import App, {
  AUTO_SAVE_DEBOUNCE_MS,
  RECOVERY_SNAPSHOT_DEBOUNCE_MS,
} from "../App";
import { AUTO_SAVE_STORAGE_KEY } from "../components/TitleBar/DocumentHeader";
import * as tauriClient from "../services/tauriClient";
import {
  createDefaultDocument,
  DEFAULT_FILE_NAME,
  useDocumentStore,
} from "../store/documentStore";
import type { KaghazDocument } from "../types/ast";
import type { RecoveryMeta, RecoverySnapshot } from "../types/ipc";

beforeAll(() => {
  const emptyRectList = () =>
    ({
      length: 0,
      item: () => null,
      [Symbol.iterator]: function* () {},
    }) as unknown as DOMRectList;

  const zeroRect = () =>
    ({
      x: 0,
      y: 0,
      top: 0,
      left: 0,
      bottom: 0,
      right: 0,
      width: 0,
      height: 0,
      toJSON: () => ({}),
    }) as DOMRect;

  if (typeof Text !== "undefined") {
    if (!("getClientRects" in Text.prototype)) {
      Object.defineProperty(Text.prototype, "getClientRects", {
        value: emptyRectList,
        configurable: true,
      });
    }
    if (!("getBoundingClientRect" in Text.prototype)) {
      Object.defineProperty(Text.prototype, "getBoundingClientRect", {
        value: zeroRect,
        configurable: true,
      });
    }
  }
  if (typeof Range !== "undefined") {
    if (!Range.prototype.getClientRects) {
      Range.prototype.getClientRects = emptyRectList;
    }
    if (!Range.prototype.getBoundingClientRect) {
      Range.prototype.getBoundingClientRect = zeroRect;
    }
  }
});

function makeDocWithText(text: string): KaghazDocument {
  const doc = createDefaultDocument("a4", "auto");
  doc.sections[0].blocks = [
    {
      type: "paragraph",
      id: "blk-test-1",
      style: {
        direction: "auto",
        alignment: "start",
        spacing: {
          beforeTwips: 0,
          afterTwips: 160,
          line: { mode: "multiple", factor: 1.15 },
        },
        indent: { startTwips: 0, endTwips: 0, firstLineTwips: 0 },
      },
      inlines: [{ type: "text", text, style: {} }],
    },
  ];
  return doc;
}

describe("Data Protection Suite: Unsaved Guard, Auto-Save & Crash Recovery", () => {
  let closeHandler: ((event: CloseRequestedEvent) => void | Promise<void>) | null =
    null;

  beforeEach(() => {
    localStorage.clear();
    closeHandler = null;
    useDocumentStore.getState().setDocumentSession({
      filePath: null,
      fileName: DEFAULT_FILE_NAME,
      document: createDefaultDocument("a4", "auto"),
    });

    vi.spyOn(tauriClient, "listRecoverySnapshots").mockResolvedValue([]);
    vi.spyOn(tauriClient, "saveRecoverySnapshot").mockResolvedValue(undefined);
    vi.spyOn(tauriClient, "loadRecoverySnapshot").mockRejectedValue(
      new Error("unexpected loadRecoverySnapshot"),
    );
    vi.spyOn(tauriClient, "deleteRecoverySnapshot").mockResolvedValue(undefined);
    vi.spyOn(tauriClient, "newDocument").mockImplementation(
      async (preset = "a4", dir = "auto") => ({
        filePath: null,
        fileName: DEFAULT_FILE_NAME,
        document: createDefaultDocument(preset, dir),
      }),
    );
    vi.spyOn(tauriClient, "openDocx").mockResolvedValue(null);
    vi.spyOn(tauriClient, "saveDocx").mockResolvedValue({
      saved: true,
      filePath: "/tmp/saved.docx",
      fileName: "saved.docx",
    });
    vi.spyOn(tauriClient, "subscribeLoadProgress").mockResolvedValue(() => {});
    vi.spyOn(tauriClient, "subscribeWindowCloseRequested").mockImplementation(
      async (handler) => {
        closeHandler = handler;
        return () => {
          closeHandler = null;
        };
      },
    );
    vi.spyOn(tauriClient, "destroyCurrentWindow").mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    cleanup();
    localStorage.clear();
  });

  it("guards Ctrl+N when dirty with Cancel, Don't Save, and Save (plus aborted Save As)", async () => {
    const view = render(<App />);

    await waitFor(() => {
      expect(view.container.querySelector(".ProseMirror")).not.toBeNull();
    });

    act(() => {
      useDocumentStore.getState().setDirty(true);
    });

    // 1. Ctrl+N opens ConfirmDialog instead of calling newDocument
    fireEvent.keyDown(window, { key: "n", code: "KeyN", ctrlKey: true });
    expect(view.getByTestId("unsaved-confirm-dialog")).not.toBeNull();
    expect(tauriClient.newDocument).not.toHaveBeenCalled();

    // 2. Cancel dismisses modal and keeps dirty state
    fireEvent.click(view.getByTestId("confirm-cancel-btn"));
    expect(view.queryByTestId("unsaved-confirm-dialog")).toBeNull();
    expect(useDocumentStore.getState().isDirty).toBe(true);
    expect(tauriClient.newDocument).not.toHaveBeenCalled();

    // 3. Don't Save deletes recovery snapshot and creates new document
    fireEvent.keyDown(window, { key: "n", code: "KeyN", ctrlKey: true });
    fireEvent.click(view.getByTestId("confirm-dont-save-btn"));

    await waitFor(() => {
      expect(tauriClient.deleteRecoverySnapshot).toHaveBeenCalledTimes(1);
      expect(tauriClient.newDocument).toHaveBeenCalledTimes(1);
      expect(useDocumentStore.getState().isDirty).toBe(false);
    });

    // 4. Cancelled Save As aborts pending New Document
    act(() => {
      useDocumentStore.getState().setDirty(true);
    });
    vi.mocked(tauriClient.saveDocx).mockResolvedValueOnce({
      saved: false,
      filePath: null,
      fileName: null,
    });
    fireEvent.keyDown(window, { key: "n", code: "KeyN", ctrlKey: true });
    fireEvent.click(view.getByTestId("confirm-save-btn"));

    await waitFor(() => {
      expect(tauriClient.saveDocx).toHaveBeenCalledTimes(1);
      expect(view.queryByTestId("unsaved-confirm-dialog")).toBeNull();
    });
    expect(tauriClient.newDocument).toHaveBeenCalledTimes(1);
    expect(useDocumentStore.getState().isDirty).toBe(true);

    // Wait for aborted Save As state (isDirty stays true!)
    vi.mocked(tauriClient.saveDocx).mockResolvedValueOnce({
      saved: true,
      filePath: "/tmp/clean.docx",
      fileName: "clean.docx",
    });
    act(() => {
      useDocumentStore.getState().setDirty(true);
    });
    fireEvent.keyDown(window, { key: "n", code: "KeyN", ctrlKey: true });
    fireEvent.click(view.getByTestId("confirm-save-btn"));

    await waitFor(() => {
      expect(tauriClient.saveDocx).toHaveBeenCalledTimes(2);
      expect(tauriClient.newDocument).toHaveBeenCalledTimes(2);
      expect(useDocumentStore.getState().isDirty).toBe(false);
    });
  });

  it("guards Ctrl+O and window close (onCloseRequested) when dirty", async () => {
    const view = render(<App />);

    await waitFor(() => {
      expect(closeHandler).not.toBeNull();
    });

    // Clean close: does not prevent default
    let prevented = false;
    const cleanCloseEvent = {
      event: "tauri://close-requested",
      id: 1,
      preventDefault: () => {
        prevented = true;
      },
      isPreventDefault: () => prevented,
    } as unknown as CloseRequestedEvent;

    await act(async () => {
      await closeHandler!(cleanCloseEvent);
    });
    expect(prevented).toBe(false);
    expect(view.queryByTestId("unsaved-confirm-dialog")).toBeNull();

    // Dirty Ctrl+O: prompts first, opens only after Don't Save
    act(() => {
      useDocumentStore.getState().setDirty(true);
    });
    fireEvent.keyDown(window, { key: "o", code: "KeyO", ctrlKey: true });
    expect(view.getByTestId("unsaved-confirm-dialog")).not.toBeNull();
    expect(tauriClient.openDocx).not.toHaveBeenCalled();

    fireEvent.click(view.getByTestId("confirm-dont-save-btn"));
    await waitFor(() => {
      expect(tauriClient.openDocx).toHaveBeenCalledTimes(1);
    });

    // Dirty close: prevents default synchronously and destroys window on Don't Save
    act(() => {
      useDocumentStore.getState().setDirty(true);
    });
    let dirtyPrevented = false;
    const dirtyCloseEvent = {
      event: "tauri://close-requested",
      id: 2,
      preventDefault: () => {
        dirtyPrevented = true;
      },
      isPreventDefault: () => dirtyPrevented,
    } as unknown as CloseRequestedEvent;

    await act(async () => {
      await closeHandler!(dirtyCloseEvent);
    });
    expect(dirtyPrevented).toBe(true);
    expect(view.getByTestId("unsaved-confirm-dialog")).not.toBeNull();

    fireEvent.click(view.getByTestId("confirm-dont-save-btn"));
    await waitFor(() => {
      expect(tauriClient.deleteRecoverySnapshot).toHaveBeenCalled();
      expect(tauriClient.destroyCurrentWindow).toHaveBeenCalledTimes(1);
    });
  });

  it("persists Auto-Save toggle, skips Untitled docs, and auto-saves saved docs after 30s debounce", async () => {
    const view = render(<App />);
    await waitFor(() => {
      expect(view.container.querySelector(".ProseMirror")).not.toBeNull();
    });

    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });

    const toggle = view.getByTestId("autosave-toggle");
    expect(toggle.getAttribute("aria-checked")).toBe("false");

    fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    expect(localStorage.getItem(AUTO_SAVE_STORAGE_KEY)).toBe("true");

    // Untitled document (currentPath === null): should NOT auto-save after 30s
    act(() => {
      useDocumentStore.getState().setDirty(true);
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(AUTO_SAVE_DEBOUNCE_MS + 100);
    });
    expect(tauriClient.saveDocx).not.toHaveBeenCalled();

    // Document with filePath: edit and advance 30s -> background auto-save fires
    act(() => {
      useDocumentStore.getState().setDocumentSession({
        filePath: "/tmp/notes.docx",
        fileName: "notes.docx",
        document: makeDocWithText("Draft 1"),
      });
      useDocumentStore.getState().updateMetadata({ title: "Edited Title" });
    });

    vi.mocked(tauriClient.saveDocx).mockResolvedValueOnce({
      saved: true,
      filePath: "/tmp/notes.docx",
      fileName: "notes.docx",
    });

    // Advance 20s (not enough yet)
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20_000);
    });
    expect(tauriClient.saveDocx).not.toHaveBeenCalled();

    // Advance remaining 10s -> triggers 30s auto-save
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10_500);
    });

    vi.useRealTimers();

    await waitFor(() => {
      expect(tauriClient.saveDocx).toHaveBeenCalledTimes(1);
      expect(tauriClient.saveDocx).toHaveBeenCalledWith(
        expect.objectContaining({ filePath: "/tmp/notes.docx" }),
        "notes.docx",
      );
      expect(useDocumentStore.getState().isDirty).toBe(false);
      expect(view.getByTestId("save-status-text").textContent).toBe("Auto-saved");
      expect(tauriClient.deleteRecoverySnapshot).toHaveBeenCalled();
    });
  });

  it("writes crash-recovery snapshots every 15s for dirty Untitled docs and deletes on Ctrl+S", async () => {
    const view = render(<App />);
    await waitFor(() => {
      expect(view.container.querySelector(".ProseMirror")).not.toBeNull();
    });

    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });

    act(() => {
      useDocumentStore.getState().updateMetadata({ title: "Unsaved Draft" });
    });

    await act(async () => {
      await vi.advanceTimersByTimeAsync(RECOVERY_SNAPSHOT_DEBOUNCE_MS - 1000);
    });
    expect(tauriClient.saveRecoverySnapshot).not.toHaveBeenCalled();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1500);
    });

    vi.useRealTimers();

    await waitFor(() => {
      expect(tauriClient.saveRecoverySnapshot).toHaveBeenCalledTimes(1);
      expect(tauriClient.saveRecoverySnapshot).toHaveBeenCalledWith(
        expect.stringMatching(/^doc-/),
        null,
        DEFAULT_FILE_NAME,
        expect.objectContaining({ schemaVersion: 1 }),
      );
    });

    // Explicit Ctrl+S deletes recovery snapshot
    fireEvent.keyDown(window, { key: "s", code: "KeyS", ctrlKey: true });
    await waitFor(() => {
      expect(tauriClient.saveDocx).toHaveBeenCalledTimes(1);
      expect(tauriClient.deleteRecoverySnapshot).toHaveBeenCalled();
    });
  });

  it("shows RecoveryModal on startup and restores or discards snapshots", async () => {
    const snaps: RecoveryMeta[] = [
      {
        id: "snap-1",
        originalPath: null,
        title: "Untitled.docx",
        updatedAt: 1_700_000_000_000,
      },
      {
        id: "snap-2",
        originalPath: "/tmp/report.docx",
        title: "report.docx",
        updatedAt: 1_700_000_050_000,
      },
    ];
    const recoveredDoc = makeDocWithText("Recovered Persian سلام");
    const fullSnapshot: RecoverySnapshot = {
      id: "snap-2",
      originalPath: "/tmp/report.docx",
      title: "report.docx",
      updatedAt: 1_700_000_050_000,
      document: recoveredDoc,
    };

    vi.mocked(tauriClient.listRecoverySnapshots).mockResolvedValueOnce(snaps);
    vi.mocked(tauriClient.loadRecoverySnapshot).mockResolvedValueOnce(fullSnapshot);

    const view = render(<App />);

    await waitFor(() => {
      expect(view.getByTestId("recovery-modal")).not.toBeNull();
      expect(view.getByTestId("recovery-item-snap-1")).not.toBeNull();
      expect(view.getByTestId("recovery-item-snap-2")).not.toBeNull();
    });

    // Discard snap-1
    fireEvent.click(view.getByTestId("recovery-discard-snap-1"));
    await waitFor(() => {
      expect(tauriClient.deleteRecoverySnapshot).toHaveBeenCalledWith("snap-1");
      expect(view.queryByTestId("recovery-item-snap-1")).toBeNull();
    });

    // Restore snap-2
    fireEvent.click(view.getByTestId("recovery-restore-snap-2"));
    await waitFor(() => {
      expect(tauriClient.loadRecoverySnapshot).toHaveBeenCalledWith("snap-2");
      expect(view.queryByTestId("recovery-modal")).toBeNull();
      expect(useDocumentStore.getState().currentPath).toBe("/tmp/report.docx");
      expect(useDocumentStore.getState().fileName).toBe("report.docx");
      expect(useDocumentStore.getState().isDirty).toBe(true);
      expect(view.container.querySelector(".ProseMirror")?.textContent).toContain(
        "Recovered Persian سلام",
      );
    });
  });

  it("prompts RecoveryModal when opening a .docx that has a newer recovery snapshot", async () => {
    const view = render(<App />);
    await waitFor(() => {
      expect(view.container.querySelector(".ProseMirror")).not.toBeNull();
    });

    const diskDoc = makeDocWithText("Old disk version");
    vi.mocked(tauriClient.openDocx).mockResolvedValueOnce({
      filePath: "/tmp/contract.docx",
      fileName: "contract.docx",
      document: diskDoc,
    });
    vi.mocked(tauriClient.listRecoverySnapshots).mockResolvedValueOnce([
      {
        id: "snap-contract",
        originalPath: "/tmp/contract.docx",
        title: "contract.docx",
        updatedAt: 2_000_000,
        originalModifiedAt: 1_000_000,
      },
    ]);

    fireEvent.keyDown(window, { key: "o", code: "KeyO", ctrlKey: true });

    await waitFor(() => {
      expect(view.getByTestId("recovery-modal")).not.toBeNull();
      expect(view.getByTestId("recovery-item-snap-contract")).not.toBeNull();
    });
  });
});
