// @vitest-environment jsdom
import { Editor } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import { afterEach, describe, expect, it } from "vitest";
import {
  MAX_RENDERED_DECORATIONS,
  SearchReplaceExtension,
  normalizePersianChars,
  searchReplacePluginKey,
} from "../SearchReplace";

const activeEditors: Editor[] = [];

function createTestEditor(content: string | Record<string, unknown>): Editor {
  const editor = new Editor({
    extensions: [StarterKit, SearchReplaceExtension],
    content,
  });
  activeEditors.push(editor);
  return editor;
}

afterEach(() => {
  while (activeEditors.length > 0) {
    activeEditors.pop()?.destroy();
  }
});

describe("SearchReplaceExtension", () => {
  it("normalizes Arabic Kaf/Yeh (ك, ي, ى) to Persian (ک, ی) while preserving exact positions", () => {
    expect(normalizePersianChars("كتاب علي و موسى")).toBe("کتاب علی و موسی");

    const editor = createTestEditor(
      "<p>کتاب اول و كتاب دوم و علی و علي و موسى</p>",
    );

    // Search using Persian Kaf — matches both Persian کتاب and Arabic كتاب
    editor.commands.setSearchQuery("کتاب");
    let state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.normalizePersian).toBe(true);
    expect(state.matches).toHaveLength(2);
    expect(
      editor.state.doc.textBetween(state.matches[0].from, state.matches[0].to),
    ).toBe("کتاب");
    expect(
      editor.state.doc.textBetween(state.matches[1].from, state.matches[1].to),
    ).toBe("كتاب");

    // Search using Arabic Yeh — matches both Persian علی and Arabic علي
    editor.commands.setSearchQuery("علي");
    state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.matches).toHaveLength(2);
    expect(
      editor.state.doc.textBetween(state.matches[0].from, state.matches[0].to),
    ).toBe("علی");
    expect(
      editor.state.doc.textBetween(state.matches[1].from, state.matches[1].to),
    ).toBe("علي");

    // Search Persian ی against Arabic ى (Alef Maksura)
    editor.commands.setSearchQuery("موسی");
    state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.matches).toHaveLength(1);
    expect(
      editor.state.doc.textBetween(state.matches[0].from, state.matches[0].to),
    ).toBe("موسى");

    // Disabling Persian normalization matches only exact code points
    editor.commands.setSearchQuery("کتاب", { normalizePersian: false });
    state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.matches).toHaveLength(1);
    expect(
      editor.state.doc.textBetween(state.matches[0].from, state.matches[0].to),
    ).toBe("کتاب");
  });

  it("cycles through matches with nextMatch and prevMatch including wrap-around", () => {
    const editor = createTestEditor("<p>alpha beta alpha gamma alpha</p>");

    editor.commands.setSearchQuery("alpha");
    let state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.matches).toHaveLength(3);
    expect(state.activeIndex).toBe(0);

    editor.commands.nextMatch();
    state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.activeIndex).toBe(1);

    editor.commands.nextMatch();
    state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.activeIndex).toBe(2);

    // Wrap around forward: 2 -> 0
    editor.commands.nextMatch();
    state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.activeIndex).toBe(0);

    // Wrap around backward: 0 -> 2
    editor.commands.prevMatch();
    state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.activeIndex).toBe(2);

    editor.commands.prevMatch();
    state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.activeIndex).toBe(1);
  });

  it("supports case-insensitive and case-sensitive search", () => {
    const editor = createTestEditor("<p>Kaghaz kaghaz KAGHAZ</p>");

    editor.commands.setSearchQuery("kaghaz", { caseSensitive: false });
    expect(searchReplacePluginKey.getState(editor.state)!.matches).toHaveLength(
      3,
    );

    editor.commands.setSearchQuery("Kaghaz", { caseSensitive: true });
    const state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.matches).toHaveLength(1);
    expect(
      editor.state.doc.textBetween(state.matches[0].from, state.matches[0].to),
    ).toBe("Kaghaz");
  });

  it("replaces the active match with replaceCurrent and updates remaining matches", () => {
    const editor = createTestEditor("<p>سلام دنیا و سلام ایران و سلام کاغذ</p>");

    editor.commands.setSearchQuery("سلام");
    editor.commands.nextMatch(); // activeIndex = 1 (second "سلام")
    expect(searchReplacePluginKey.getState(editor.state)!.activeIndex).toBe(1);

    editor.commands.replaceCurrent("درود");
    expect(editor.getText()).toBe("سلام دنیا و درود ایران و سلام کاغذ");

    const state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.matches).toHaveLength(2);
    expect(state.activeIndex).toBe(1);
  });

  it("replaces all matches (including Arabic/Persian variants) in a single undoable transaction", () => {
    const editor = createTestEditor(
      "<p>کتاب اول</p><p>كتاب دوم</p><p>کتاب سوم</p>",
    );

    editor.commands.setSearchQuery("کتاب");
    expect(searchReplacePluginKey.getState(editor.state)!.matches).toHaveLength(
      3,
    );

    editor.commands.replaceAll("دفتر");
    expect(editor.getText()).toBe("دفتر اول\n\nدفتر دوم\n\nدفتر سوم");
    expect(searchReplacePluginKey.getState(editor.state)!.matches).toHaveLength(
      0,
    );
    expect(searchReplacePluginKey.getState(editor.state)!.activeIndex).toBe(-1);

    // Single undo reverts all 3 replacements at once
    editor.commands.undo();
    expect(editor.getText()).toBe("کتاب اول\n\nكتاب دوم\n\nکتاب سوم");
  });

  it("clears search state and decorations with clearSearch", () => {
    const editor = createTestEditor("<p>test one test two</p>");
    editor.commands.setSearchQuery("test");
    expect(searchReplacePluginKey.getState(editor.state)!.matches).toHaveLength(
      2,
    );

    editor.commands.clearSearch();
    const state = searchReplacePluginKey.getState(editor.state)!;
    expect(state.query).toBe("");
    expect(state.matches).toHaveLength(0);
    expect(state.activeIndex).toBe(-1);
    expect(state.decorations.find()).toHaveLength(0);
  });

  it("caps rendered decorations at 2000 while keeping exact total match count", () => {
    const totalExpected = MAX_RENDERED_DECORATIONS + 250;
    const paragraphs = Array.from(
      { length: totalExpected },
      () => "<p>word</p>",
    ).join("");
    const editor = createTestEditor(paragraphs);

    editor.commands.setSearchQuery("word");
    const state = searchReplacePluginKey.getState(editor.state)!;

    expect(state.matches).toHaveLength(totalExpected);
    expect(state.decorations.find()).toHaveLength(MAX_RENDERED_DECORATIONS);

    // Navigate backward to wrap to the last match (index 2249) and verify active decoration still renders
    editor.commands.prevMatch();
    const wrappedState = searchReplacePluginKey.getState(editor.state)!;
    expect(wrappedState.activeIndex).toBe(totalExpected - 1);
    const rendered = wrappedState.decorations.find();
    expect(rendered).toHaveLength(MAX_RENDERED_DECORATIONS);
    const lastMatch = wrappedState.matches[totalExpected - 1];
    const hasActiveDecoration = rendered.some(
      (deco) => deco.from === lastMatch.from && deco.to === lastMatch.to,
    );
    expect(hasActiveDecoration).toBe(true);
  });
});
