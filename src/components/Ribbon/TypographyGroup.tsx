import type { Editor } from "@tiptap/react";
import {
  Bold,
  Highlighter,
  Italic,
  Palette,
  Strikethrough,
  Subscript,
  Superscript,
  Underline,
} from "lucide-react";
import type { TextDirection } from "../../types/ast";
import type { FontPresetOption } from "../../types/ui";

export interface TypographyGroupProps {
  editor: Editor | null;
}

const FONT_PRESETS: FontPresetOption[] = [
  {
    label: "Inter + Vazirmatn (Auto)",
    fontFamily: "Inter",
    csFontFamily: "Vazirmatn",
    scriptHint: "mixed",
  },
  {
    label: "Vazirmatn (Persian)",
    fontFamily: "Vazirmatn",
    csFontFamily: "Vazirmatn",
    scriptHint: "persian",
  },
  {
    label: "Tahoma (Classic RTL)",
    fontFamily: "Tahoma",
    csFontFamily: "Tahoma",
    scriptHint: "persian",
  },
  {
    label: "Inter (Latin Sans)",
    fontFamily: "Inter",
    csFontFamily: "Vazirmatn",
    scriptHint: "latin",
  },
  {
    label: "Liberation Serif",
    fontFamily: "Liberation Serif",
    csFontFamily: "Vazirmatn",
    scriptHint: "latin",
  },
];

const FONT_SIZES = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72];

export function TypographyGroup({ editor }: TypographyGroupProps) {
  const textStyleAttrs = (editor?.getAttributes("textStyle") ?? {}) as {
    fontFamily?: string | null;
    csFontFamily?: string | null;
    fontSizePt?: number | null;
    color?: string | null;
    backgroundColor?: string | null;
    direction?: TextDirection | null;
  };

  const currentPresetValue =
    textStyleAttrs.fontFamily || textStyleAttrs.csFontFamily
      ? `${textStyleAttrs.fontFamily ?? ""}|${textStyleAttrs.csFontFamily ?? ""}`
      : "";

  const currentFontSize =
    typeof textStyleAttrs.fontSizePt === "number"
      ? String(textStyleAttrs.fontSizePt)
      : "11";

  const isBold = editor?.isActive("bold") ?? false;
  const isItalic = editor?.isActive("italic") ?? false;
  const isUnderline = editor?.isActive("underline") ?? false;
  const isStrike = editor?.isActive("strike") ?? false;
  const isSuper =
    editor?.isActive("scriptPosition", { script: "superscript" }) ?? false;
  const isSub =
    editor?.isActive("scriptPosition", { script: "subscript" }) ?? false;

  const activeColor = textStyleAttrs.color ?? "#0F172A";
  const activeBgColor = textStyleAttrs.backgroundColor ?? "#FEF08A";

  const handleFontPresetChange = (value: string) => {
    if (!editor) return;
    if (value === "") {
      editor.chain().focus().setFontPair(null, null).run();
      return;
    }
    const [latin, cs] = value.split("|");
    editor
      .chain()
      .focus()
      .setFontPair(latin || null, cs || null)
      .run();
  };

  const handleFontSizeChange = (value: string) => {
    if (!editor) return;
    const parsed = Number(value);
    if (Number.isFinite(parsed) && parsed > 0) {
      editor.chain().focus().setFontSizePt(parsed).run();
    }
  };

  const toggleButtonClass = (active: boolean) =>
    `inline-flex h-7 w-7 items-center justify-center rounded border text-xs transition-colors ${
      active
        ? "border-blue-300 bg-blue-50 text-blue-700"
        : "border-transparent text-slate-700 hover:border-slate-200 hover:bg-slate-100"
    }`;

  return (
    <div className="flex flex-col gap-1 border-r border-slate-200 pr-3">
      <div className="flex items-center gap-1.5">
        <select
          aria-label="Font Family"
          disabled={!editor}
          value={currentPresetValue}
          onChange={(e) => handleFontPresetChange(e.target.value)}
          className="h-7 max-w-[175px] rounded border border-slate-200 bg-white px-2 text-xs text-slate-800 focus:border-blue-400 focus:outline-none disabled:opacity-50"
        >
          <option value="">Default Font</option>
          {FONT_PRESETS.map((preset) => {
            const key = `${preset.fontFamily}|${preset.csFontFamily}`;
            return (
              <option key={preset.label} value={key}>
                {preset.label}
              </option>
            );
          })}
        </select>

        <select
          aria-label="Font Size"
          disabled={!editor}
          value={currentFontSize}
          onChange={(e) => handleFontSizeChange(e.target.value)}
          className="h-7 w-16 rounded border border-slate-200 bg-white px-1.5 text-xs text-slate-800 focus:border-blue-400 focus:outline-none disabled:opacity-50"
        >
          {FONT_SIZES.map((size) => (
            <option key={size} value={String(size)}>
              {size} pt
            </option>
          ))}
        </select>
      </div>

      <div className="flex items-center gap-0.5">
        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().toggleBold().run()}
          className={toggleButtonClass(isBold)}
          title="Bold (Ctrl+B)"
          aria-label="Bold"
          aria-pressed={isBold}
        >
          <Bold className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().toggleItalic().run()}
          className={toggleButtonClass(isItalic)}
          title="Italic (Ctrl+I)"
          aria-label="Italic"
          aria-pressed={isItalic}
        >
          <Italic className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().toggleUnderline().run()}
          className={toggleButtonClass(isUnderline)}
          title="Underline (Ctrl+U)"
          aria-label="Underline"
          aria-pressed={isUnderline}
        >
          <Underline className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().toggleStrike().run()}
          className={toggleButtonClass(isStrike)}
          title="Strikethrough (Ctrl+Shift+X)"
          aria-label="Strikethrough"
          aria-pressed={isStrike}
        >
          <Strikethrough className="h-3.5 w-3.5" />
        </button>

        <div className="mx-1 h-4 w-px bg-slate-200" />

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().toggleSubscript().run()}
          className={toggleButtonClass(isSub)}
          title="Subscript"
          aria-label="Subscript"
          aria-pressed={isSub}
        >
          <Subscript className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().toggleSuperscript().run()}
          className={toggleButtonClass(isSuper)}
          title="Superscript"
          aria-label="Superscript"
          aria-pressed={isSuper}
        >
          <Superscript className="h-3.5 w-3.5" />
        </button>

        <div className="mx-1 h-4 w-px bg-slate-200" />

        {/* Text Color */}
        <label
          className="inline-flex h-7 cursor-pointer items-center gap-1 rounded border border-transparent px-1.5 text-slate-700 hover:border-slate-200 hover:bg-slate-100"
          title="Text Color"
        >
          <Palette className="h-3.5 w-3.5" />
          <input
            type="color"
            aria-label="Text Color"
            disabled={!editor}
            value={activeColor}
            onChange={(e) =>
              editor
                ?.chain()
                .focus()
                .setTextColor(e.target.value.toUpperCase())
                .run()
            }
            className="h-4 w-4 cursor-pointer border-0 bg-transparent p-0"
          />
        </label>

        {/* Highlight / Shading Color */}
        <label
          className="inline-flex h-7 cursor-pointer items-center gap-1 rounded border border-transparent px-1.5 text-slate-700 hover:border-slate-200 hover:bg-slate-100"
          title="Text Highlight"
        >
          <Highlighter className="h-3.5 w-3.5" />
          <input
            type="color"
            aria-label="Highlight Color"
            disabled={!editor}
            value={activeBgColor}
            onChange={(e) =>
              editor
                ?.chain()
                .focus()
                .setTextBackgroundColor(e.target.value.toUpperCase())
                .run()
            }
            className="h-4 w-4 cursor-pointer border-0 bg-transparent p-0"
          />
        </label>

        {textStyleAttrs.backgroundColor && (
          <button
            type="button"
            disabled={!editor}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().unsetTextBackgroundColor().run()}
            className="rounded px-1 py-0.5 text-[10px] text-slate-500 hover:bg-slate-100"
            title="Clear Highlight"
          >
            Clear
          </button>
        )}
      </div>
    </div>
  );
}
