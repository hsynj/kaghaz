// @vitest-environment jsdom
import {
  cleanup,
  render,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import * as tauriClient from "../services/tauriClient";
import {
  createDefaultDocument,
  DEFAULT_FILE_NAME,
  useDocumentStore,
} from "../store/documentStore";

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

function makeDocWithText(text: string) {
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

describe("CLI Startup Open & File Association Tests", () => {
  beforeEach(() => {
    localStorage.clear();
    useDocumentStore.getState().setDocumentSession({
      filePath: null,
      fileName: DEFAULT_FILE_NAME,
      document: createDefaultDocument("a4", "auto"),
    });

    vi.spyOn(tauriClient, "takePendingOpenPath").mockResolvedValue(null);
    vi.spyOn(tauriClient, "listRecoverySnapshots").mockResolvedValue([]);
    vi.spyOn(tauriClient, "saveRecoverySnapshot").mockResolvedValue(undefined);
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
    vi.spyOn(tauriClient, "subscribeWindowCloseRequested").mockResolvedValue(() => {});
    vi.spyOn(tauriClient, "destroyCurrentWindow").mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
    cleanup();
    localStorage.clear();
  });

  it("Test 1: takePendingOpenPath() returns null gracefully in non-Tauri/test environments", async () => {
    vi.mocked(tauriClient.takePendingOpenPath).mockRestore();
    expect(tauriClient.isTauriRuntime()).toBe(false);
    const res = await tauriClient.takePendingOpenPath();
    expect(res).toBeNull();
  });

  it("Test 2: When takePendingOpenPath resolves to a path, App automatically calls openDocx and renders loaded document text", async () => {
    const filePath = "/tmp/cli-arg.docx";
    const fileDoc = makeDocWithText("Hello CLI Startup");
    vi.mocked(tauriClient.takePendingOpenPath).mockResolvedValueOnce(filePath);
    vi.mocked(tauriClient.openDocx).mockResolvedValueOnce({
      filePath,
      fileName: "cli-arg.docx",
      document: fileDoc,
    });

    const view = render(<App />);

    await waitFor(() => {
      expect(tauriClient.takePendingOpenPath).toHaveBeenCalledTimes(1);
      expect(tauriClient.openDocx).toHaveBeenCalledWith(filePath, expect.any(Object));
      expect(useDocumentStore.getState().currentPath).toBe(filePath);
      expect(useDocumentStore.getState().fileName).toBe("cli-arg.docx");
      expect(view.container.querySelector(".ProseMirror")?.textContent).toContain("Hello CLI Startup");
    });
  });

  it("Test 3: When takePendingOpenPath resolves to a path and listRecoverySnapshots returns a newer snapshot, App opens file and prompts recovery-modal", async () => {
    const filePath = "/tmp/cli-arg.docx";
    const fileDoc = makeDocWithText("CLI Document Base");
    vi.mocked(tauriClient.takePendingOpenPath).mockResolvedValueOnce(filePath);
    vi.mocked(tauriClient.openDocx).mockResolvedValueOnce({
      filePath,
      fileName: "cli-arg.docx",
      document: fileDoc,
    });
    vi.mocked(tauriClient.listRecoverySnapshots).mockResolvedValueOnce([
      {
        id: "snap-cli",
        originalPath: filePath,
        title: "cli-arg.docx",
        updatedAt: 2_000_000,
        originalModifiedAt: 1_000_000,
      },
    ]);

    const view = render(<App />);

    await waitFor(() => {
      expect(tauriClient.takePendingOpenPath).toHaveBeenCalledTimes(1);
      expect(tauriClient.openDocx).toHaveBeenCalledWith(filePath, expect.any(Object));
      expect(useDocumentStore.getState().currentPath).toBe(filePath);
      expect(view.getByTestId("recovery-modal")).not.toBeNull();
      expect(view.getByTestId("recovery-item-snap-cli")).not.toBeNull();
    });
  });
});
