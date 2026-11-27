import type { Editor } from "@tiptap/react";
import { useEffect, useState } from "react";
import { useDocumentStore } from "../../store/documentStore";
import type { RibbonTab } from "../../types/ui";
import { InsertGroup } from "./InsertGroup";
import { PageLayoutGroup } from "./PageLayoutGroup";
import { ParagraphGroup } from "./ParagraphGroup";
import { TypographyGroup } from "./TypographyGroup";

export interface RibbonToolbarProps {
  editor: Editor | null;
}

const RIBBON_TABS: { id: RibbonTab; label: string }[] = [
  { id: "home", label: "Home" },
  { id: "insert", label: "Insert" },
  { id: "layout", label: "Layout" },
];

export function RibbonToolbar({ editor }: RibbonToolbarProps) {
  const activeRibbonTab = useDocumentStore((state) => state.activeRibbonTab);
  const setActiveRibbonTab = useDocumentStore(
    (state) => state.setActiveRibbonTab,
  );

  // Subscribe to TipTap transactions so active formatting indicators stay synced
  const [, setTransactionTick] = useState(0);

  useEffect(() => {
    if (!editor) {
      return;
    }
    const handleTransaction = () => {
      setTransactionTick((n) => (n + 1) % 100000);
    };
    editor.on("transaction", handleTransaction);
    return () => {
      editor.off("transaction", handleTransaction);
    };
  }, [editor]);

  return (
    <section
      className="kaghaz-no-print shrink-0 border-b border-slate-200 bg-white select-none"
      aria-label="Formatting Ribbon"
      data-testid="ribbon-toolbar"
    >
      {/* Ribbon Tab Bar */}
      <div className="flex items-center gap-1 border-b border-slate-100 bg-slate-50/70 px-3 pt-1">
        {RIBBON_TABS.map((tab) => {
          const isActive = activeRibbonTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={isActive}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setActiveRibbonTab(tab.id)}
              className={`rounded-t-md border-b-2 px-3 py-1.5 text-xs font-medium transition-colors ${
                isActive
                  ? "border-blue-600 bg-white text-blue-700"
                  : "border-transparent text-slate-600 hover:bg-slate-200/50 hover:text-slate-900"
              }`}
            >
              {tab.label}
            </button>
          );
        })}
      </div>

      {/* Active Ribbon Panel */}
      <div className="relative z-30 flex min-h-[68px] flex-wrap items-center gap-4 overflow-visible px-3 py-2">
        {activeRibbonTab === "home" && (
          <>
            <TypographyGroup editor={editor} />
            <ParagraphGroup editor={editor} />
          </>
        )}
        {activeRibbonTab === "insert" && <InsertGroup editor={editor} />}
        {activeRibbonTab === "layout" && <PageLayoutGroup />}
      </div>
    </section>
  );
}
