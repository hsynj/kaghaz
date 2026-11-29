import type { Editor } from "@tiptap/react";
import {
  AlignCenter,
  AlignJustify,
  AlignLeft,
  AlignRight,
  List,
  ListOrdered,
} from "lucide-react";
import type {
  HeadingLevel,
  ParagraphSpacing,
  TextAlignment,
  TextDirection,
} from "../../types/ast";

export interface ParagraphGroupProps {
  editor: Editor | null;
}

const LINE_SPACINGS = [1.0, 1.15, 1.5, 2.0];

export function ParagraphGroup({ editor }: ParagraphGroupProps) {
  const isHeading1 = editor?.isActive("heading", { level: 1 }) ?? false;
  const isHeading2 = editor?.isActive("heading", { level: 2 }) ?? false;
  const isHeading3 = editor?.isActive("heading", { level: 3 }) ?? false;
  const isNormal =
    !isHeading1 && !isHeading2 && !isHeading3 && (editor?.isActive("paragraph") ?? false);

  const activeBlockAttrs = (
    editor?.isActive("heading")
      ? editor.getAttributes("heading")
      : editor?.getAttributes("paragraph")
  ) as {
    dir?: TextDirection;
    alignment?: TextAlignment;
    spacing?: ParagraphSpacing;
  };

  const currentDir: TextDirection = activeBlockAttrs?.dir ?? "auto";
  const currentAlignment: TextAlignment = activeBlockAttrs?.alignment ?? "start";
  const currentLineFactor =
    activeBlockAttrs?.spacing?.line?.mode === "multiple"
      ? String(activeBlockAttrs.spacing.line.factor)
      : "1.15";

  const isBulletList = editor?.isActive("bulletList") ?? false;
  const isOrderedList = editor?.isActive("orderedList") ?? false;
  const orderedListAttrs = (editor?.getAttributes("orderedList") ?? {}) as {
    numberFormat?: string;
  };
  const isPersianList =
    isOrderedList && orderedListAttrs.numberFormat === "persian";
  const isDecimalList =
    isOrderedList && orderedListAttrs.numberFormat !== "persian";

  const pillClass = (active: boolean) =>
    `inline-flex h-7 items-center justify-center rounded border px-2 text-xs font-medium transition-colors ${
      active
        ? "border-blue-300 bg-blue-50 text-blue-700"
        : "border-transparent text-slate-700 hover:border-slate-200 hover:bg-slate-100"
    }`;

  const iconButtonClass = (active: boolean) =>
    `inline-flex h-7 w-7 items-center justify-center rounded border text-xs transition-colors ${
      active
        ? "border-blue-300 bg-blue-50 text-blue-700"
        : "border-transparent text-slate-700 hover:border-slate-200 hover:bg-slate-100"
    }`;

  const setHeadingLevel = (level: HeadingLevel | null) => {
    if (!editor) return;
    if (level === null) {
      editor.chain().focus().setParagraph().run();
    } else {
      editor.chain().focus().toggleHeading({ level }).run();
    }
  };

  return (
    <div className="flex flex-col gap-1">
      {/* Row 1: BiDi Direction + Block Style Pills + Line Spacing */}
      <div className="flex flex-wrap items-center gap-1">
        <div
          className="inline-flex items-center rounded border border-slate-200 bg-slate-50 p-0.5"
          role="group"
          aria-label="Text Direction"
        >
          <button
            type="button"
            disabled={!editor}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().setTextDirection("rtl").run()}
            className={`rounded px-2 py-0.5 text-[11px] font-medium ${
              currentDir === "rtl"
                ? "bg-white text-blue-700 shadow-2xs"
                : "text-slate-600 hover:text-slate-900"
            }`}
            title="Right-to-Left (Ctrl+Shift+Right)"
          >
            ¶← RTL
          </button>
          <button
            type="button"
            disabled={!editor}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().setTextDirection("ltr").run()}
            className={`rounded px-2 py-0.5 text-[11px] font-medium ${
              currentDir === "ltr"
                ? "bg-white text-blue-700 shadow-2xs"
                : "text-slate-600 hover:text-slate-900"
            }`}
            title="Left-to-Right (Ctrl+Shift+Left)"
          >
            →¶ LTR
          </button>
          <button
            type="button"
            disabled={!editor}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => editor?.chain().focus().setTextDirection("auto").run()}
            className={`rounded px-2 py-0.5 text-[11px] font-medium ${
              currentDir === "auto"
                ? "bg-white text-blue-700 shadow-2xs"
                : "text-slate-600 hover:text-slate-900"
            }`}
            title="Automatic First-Strong Direction"
          >
            Auto
          </button>
        </div>

        <div className="mx-0.5 h-4 w-px bg-slate-200" />

        <div className="flex items-center gap-0.5" role="group" aria-label="Heading Styles">
          <button
            type="button"
            disabled={!editor}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => setHeadingLevel(null)}
            className={pillClass(isNormal)}
            title="Normal Paragraph (Ctrl+Alt+0)"
          >
            Normal
          </button>
          <button
            type="button"
            disabled={!editor}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => setHeadingLevel(1)}
            className={pillClass(isHeading1)}
            title="Heading 1 (Ctrl+Alt+1)"
          >
            H1
          </button>
          <button
            type="button"
            disabled={!editor}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => setHeadingLevel(2)}
            className={pillClass(isHeading2)}
            title="Heading 2 (Ctrl+Alt+2)"
          >
            H2
          </button>
          <button
            type="button"
            disabled={!editor}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => setHeadingLevel(3)}
            className={pillClass(isHeading3)}
            title="Heading 3 (Ctrl+Alt+3)"
          >
            H3
          </button>
        </div>

        <div className="mx-0.5 h-4 w-px bg-slate-200" />

        <select
          aria-label="Line Spacing"
          disabled={!editor}
          value={currentLineFactor}
          onChange={(e) => {
            const factor = Number(e.target.value);
            if (Number.isFinite(factor)) {
              editor
                ?.chain()
                .focus()
                .setLineSpacing({ mode: "multiple", factor })
                .run();
            }
          }}
          className="h-7 rounded border border-slate-200 bg-white px-1.5 text-xs text-slate-800 focus:border-blue-400 focus:outline-none disabled:opacity-50"
          title="Line Spacing"
        >
          {LINE_SPACINGS.map((factor) => (
            <option key={factor} value={String(factor)}>
              Line {factor}×
            </option>
          ))}
        </select>
      </div>

      {/* Row 2: Alignment + Lists + ZWNJ */}
      <div className="flex items-center gap-0.5">
        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().setTextAlignment("start").run()}
          className={iconButtonClass(currentAlignment === "start" || currentAlignment === "left")}
          title="Align Left (Ctrl+Shift+L)"
          aria-label="Align Start"
        >
          <AlignLeft className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().setTextAlignment("center").run()}
          className={iconButtonClass(currentAlignment === "center")}
          title="Align Center (Ctrl+Shift+E)"
          aria-label="Align Center"
        >
          <AlignCenter className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().setTextAlignment("end").run()}
          className={iconButtonClass(currentAlignment === "end" || currentAlignment === "right")}
          title="Align Right (Ctrl+Shift+R)"
          aria-label="Align End"
        >
          <AlignRight className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().setTextAlignment("justify").run()}
          className={iconButtonClass(currentAlignment === "justify")}
          title="Justify (Ctrl+Shift+J)"
          aria-label="Justify"
        >
          <AlignJustify className="h-3.5 w-3.5" />
        </button>

        <div className="mx-1 h-4 w-px bg-slate-200" />

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().toggleBulletList().run()}
          className={iconButtonClass(isBulletList)}
          title="Bullet List (Ctrl+Shift+8)"
          aria-label="Bullet List"
        >
          <List className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() =>
            editor?.chain().focus().setOrderedListFormat("decimal").run()
          }
          className={pillClass(isDecimalList)}
          title="Numbered List (Ctrl+Shift+7)"
          aria-label="Decimal Ordered List"
        >
          <ListOrdered className="mr-1 h-3.5 w-3.5" />
          <span>1.2.3</span>
        </button>

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() =>
            editor?.chain().focus().setOrderedListFormat("persian").run()
          }
          className={pillClass(isPersianList)}
          title="Persian Numbered List (۱، ۲، ۳)"
          aria-label="Persian Ordered List"
        >
          <span>۱، ۲، ۳</span>
        </button>

        <div className="mx-1 h-4 w-px bg-slate-200" />

        <button
          type="button"
          disabled={!editor}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor?.chain().focus().insertZwnj().run()}
          className="inline-flex h-7 items-center rounded border border-slate-200 bg-slate-50 px-2 text-[11px] font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-40"
          title="Insert Zero-Width Non-Joiner / نیم‌فاصله (Shift+Space)"
        >
          ZWNJ نیم‌فاصله
        </button>
      </div>
    </div>
  );
}
