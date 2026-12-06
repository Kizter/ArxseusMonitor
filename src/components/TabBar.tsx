import { useRef, type KeyboardEvent } from "react";

export type TabKey =
  | "summary"
  | "specs"
  | "storage"
  | "analysis"
  | "power"
  | "game"
  | "network";

export const TABS: TabKey[] = [
  "summary",
  "specs",
  "storage",
  "analysis",
  "power",
  "game",
  "network",
];

type Props = {
  active: TabKey;
  labels: Record<TabKey, string>;
  ariaLabel: string;
  onSelect: (tab: TabKey) => void;
};

/**
 * Tab horizontal yang bisa digulir. Pola WAI-ARIA tablist: panah kiri/kanan
 * memindahkan fokus dan pilihan, Home/End ke ujung.
 */
export function TabBar({ active, labels, ariaLabel, onSelect }: Props) {
  const refs = useRef<Record<string, HTMLButtonElement | null>>({});

  const move = (target: TabKey) => {
    onSelect(target);
    refs.current[target]?.focus();
    refs.current[target]?.scrollIntoView({ block: "nearest", inline: "nearest" });
  };

  const onKeyDown = (event: KeyboardEvent, index: number) => {
    let next = index;
    if (event.key === "ArrowRight") next = (index + 1) % TABS.length;
    else if (event.key === "ArrowLeft") next = (index - 1 + TABS.length) % TABS.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = TABS.length - 1;
    else return;

    event.preventDefault();
    move(TABS[next]);
  };

  return (
    <div className="border-b border-line">
      <div
        role="tablist"
        aria-label={ariaLabel}
        className="mx-auto flex w-full max-w-4xl gap-1 overflow-x-auto px-4 py-2"
      >
        {TABS.map((tab, index) => {
          const selected = tab === active;
          return (
            <button
              key={tab}
              ref={(element) => {
                refs.current[tab] = element;
              }}
              type="button"
              role="tab"
              id={`tab-${tab}`}
              aria-selected={selected}
              aria-controls="tab-panel"
              tabIndex={selected ? 0 : -1}
              onClick={() => onSelect(tab)}
              onKeyDown={(event) => onKeyDown(event, index)}
              className={`shrink-0 rounded-md border px-2.5 py-1 text-sm transition-colors duration-[80ms] ${
                selected
                  ? "border-line bg-overlay font-semibold text-ink shadow-[inset_0_-2px_0_0_var(--color-accent)]"
                  : "border-transparent text-muted hover:bg-surface hover:text-ink"
              }`}
            >
              {labels[tab]}
            </button>
          );
        })}
      </div>
    </div>
  );
}
