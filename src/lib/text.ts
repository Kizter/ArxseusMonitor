import { dictionary, formatNumber, type Dictionary } from "./i18n";
import type { Finding, Language } from "./types";

/**
 * Perangkai kalimat dari kunci + parameter yang dikirim Rust.
 *
 * - Template memakai `{nama}`; angka diformat sesuai bahasa, `null` jadi "—".
 * - Nilai teks parameter diterjemahkan bila ada kunci `p.<param>.<nilai>`
 *   (mis. `p.which.gpu` → "GPU"), supaya template tidak perlu cabang.
 * - Kunci yang tidak ada dikembalikan apa adanya: lebih baik terlihat jelas
 *   daripada diam-diam kosong.
 */
export type Translate = (
  key: string,
  params?: Record<string, unknown>,
) => string;

export function translator(dict: Dictionary, language: Language): Translate {
  return (key, params = {}) => {
    const template = dict.x[key];
    if (template === undefined) return key;

    return template.replace(/\{(\w+)\}/g, (_match, name: string) => {
      const value = params[name];
      if (value === null || value === undefined) return "—";
      if (typeof value === "number") return formatNumber(language, value, 1);
      const text = String(value);
      return dict.x[`p.${name}.${text}`] ?? text;
    });
  };
}

export function useTranslator(language: Language): {
  dict: Dictionary;
  t: Translate;
} {
  const dict = dictionary(language);
  return { dict, t: translator(dict, language) };
}

/** Kalimat sebuah temuan (`f.<key>`). */
export function findingText(t: Translate, finding: Finding): string {
  return t(`f.${finding.key}`, finding.params);
}

export function actionText(t: Translate, key: string): string {
  return t(`a.${key}`);
}

/** 3725 → "1 j 2 mnt" / "1 h 2 min" lewat kunci `time.*`. */
export function formatDuration(t: Translate, totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (hours > 0) return t("time.hm", { h: hours, m: minutes });
  if (minutes > 0) return t("time.ms", { m: minutes, s: seconds % 60 });
  return t("time.s", { s: seconds });
}
