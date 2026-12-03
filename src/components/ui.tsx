import type { ReactNode } from "react";

import { levelBar, levelPill, levelText } from "../lib/levelStyles";
import { actionText, findingText, type Translate } from "../lib/text";
import type { Finding, Level } from "../lib/types";
import { LevelGlyph } from "./Icons";

/** Kotak bertajuk bergaya GitHub, sama dengan panel "Kenapa?". */
export function Section({
  title,
  right,
  children,
  id,
}: {
  title: string;
  right?: ReactNode;
  children: ReactNode;
  id?: string;
}) {
  const headingId = id ? `${id}-heading` : undefined;
  return (
    <section
      id={id}
      aria-labelledby={headingId}
      className="overflow-hidden rounded-md border border-line"
    >
      <div className="flex items-center justify-between gap-2 border-b border-line bg-surface px-3 py-1.5">
        <h2 id={headingId} className="text-sm font-semibold">
          {title}
        </h2>
        {right}
      </div>
      <div className="px-3 py-2.5">{children}</div>
    </section>
  );
}

export function Row({
  label,
  value,
  mono = true,
}: {
  label: string;
  value: ReactNode;
  mono?: boolean;
}) {
  return (
    <div className="flex items-baseline justify-between gap-3 border-b border-line-muted py-1 last:border-b-0">
      <span className="text-sm text-muted">{label}</span>
      <span
        className={`min-w-0 text-right text-sm break-words ${mono ? "font-mono tabular-nums" : ""}`}
      >
        {value}
      </span>
    </div>
  );
}

export function Button({
  children,
  onClick,
  primary = false,
  disabled = false,
  ariaLabel,
}: {
  children: ReactNode;
  onClick: () => void;
  primary?: boolean;
  disabled?: boolean;
  ariaLabel?: string;
}) {
  const base =
    "rounded-md border px-3 py-1.5 text-sm transition-colors duration-[80ms] disabled:cursor-not-allowed disabled:opacity-50";
  const tone = primary
    ? "border-accent-emphasis bg-accent-emphasis font-semibold text-white hover:border-accent-emphasis-hover hover:bg-accent-emphasis-hover"
    : "border-line bg-overlay text-ink hover:bg-line";
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      aria-label={ariaLabel}
      className={`${base} ${tone}`}
    >
      {children}
    </button>
  );
}

export function Pill({ level, word }: { level: Level; word: string }) {
  return (
    <span
      className={`shrink-0 rounded-full border px-2 py-px text-sm ${levelPill[level]}`}
    >
      {word}
    </span>
  );
}

export function Bar({ pct, level }: { pct: number; level: Level }) {
  return (
    <span
      aria-hidden="true"
      className="mt-1 block h-1 w-full overflow-hidden rounded-full bg-line"
    >
      <span
        className={`block h-full rounded-full ${levelBar[level]}`}
        style={{ width: `${Math.min(100, Math.max(0, pct))}%` }}
      />
    </span>
  );
}

/** Catatan kecil bernada netral/peringatan; selalu berisi teks, bukan warna saja. */
export function Note({
  children,
  level = "unknown",
}: {
  children: ReactNode;
  level?: Level;
}) {
  const tone: Record<Level, string> = {
    safe: "border-safe/40 bg-safe/10",
    warn: "border-warn/40 bg-warn/10",
    danger: "border-danger/40 bg-danger/10",
    unknown: "border-line bg-surface",
  };
  return (
    <p className={`rounded-md border px-2.5 py-1.5 text-sm ${tone[level]}`}>
      {children}
    </p>
  );
}

export function Loading({ children }: { children: ReactNode }) {
  return (
    <p role="status" className="text-sm text-muted">
      {children}
    </p>
  );
}

export function ErrorNote({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="rounded-md border border-danger/40 bg-danger/10 px-2.5 py-1.5 text-sm text-danger">
      {children}
    </p>
  );
}

/** Daftar temuan: glyph status + kalimat. Status tidak pernah hanya warna. */
export function FindingList({
  findings,
  t,
}: {
  findings: Finding[];
  t: Translate;
}) {
  return (
    <ul className="flex flex-col gap-1.5">
      {findings.map((finding, index) => (
        <li key={`${finding.key}-${index}`} className="flex items-start gap-2">
          <LevelGlyph
            level={finding.level}
            className={`mt-0.5 h-4 w-4 shrink-0 ${levelText[finding.level]}`}
          />
          <span className="text-sm">
            <span className="sr-only">{t(`level.${finding.level}`)}: </span>
            {findingText(t, finding)}
          </span>
        </li>
      ))}
    </ul>
  );
}

export function ActionList({ actions, t }: { actions: string[]; t: Translate }) {
  if (actions.length === 0) return null;
  return (
    <div className="mt-2.5 border-t border-line-muted pt-2.5">
      <p className="text-sm font-semibold">{t("common.suggestions")}</p>
      <ul className="mt-1 list-disc space-y-0.5 pl-5 marker:text-muted">
        {actions.map((action) => (
          <li key={action} className="text-sm text-muted">
            {actionText(t, action)}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Format uang tanpa pecahan untuk IDR/JPY, dua desimal untuk mata uang lain. */
export function formatMoney(language: string, amount: number, currency: string): string {
  const zeroDecimal = currency === "IDR" || currency === "JPY";
  try {
    return new Intl.NumberFormat(language === "id" ? "id-ID" : "en-US", {
      style: "currency",
      currency,
      maximumFractionDigits: zeroDecimal ? 0 : 2,
    }).format(amount);
  } catch {
    return `${currency} ${amount.toFixed(zeroDecimal ? 0 : 2)}`;
  }
}
