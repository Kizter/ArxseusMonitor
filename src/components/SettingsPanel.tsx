import { useEffect, useRef, useState } from "react";

import type { Dictionary } from "../lib/i18n";
import { translator } from "../lib/text";
import type {
  HelperStatus,
  Language,
  OverlayCorner,
  Settings,
  TempPreference,
} from "../lib/types";
import { Button } from "./ui";

type Props = {
  dict: Dictionary;
  settings: Settings;
  /** Berapa kali penyimpanan gagal berturut-turut; 0 = tidak ada galat. */
  saveError: number;
  helper: HelperStatus | null;
  onChange: (patch: Partial<Settings>) => void;
  onStartHelper: () => void;
};

const CORNERS: OverlayCorner[] = ["tl", "tr", "bl", "br"];

/**
 * Kolom angka yang baru disimpan saat selesai diedit (blur/Enter), bukan tiap
 * ketukan tombol — supaya tidak menulis berkas settings dan me-restart poller
 * berkali-kali sambil mengetik.
 */
function NumberField({
  id,
  label,
  hint,
  value,
  min,
  max,
  step,
  onCommit,
}: {
  id: string;
  label: string;
  hint: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onCommit: (value: number) => void;
}) {
  const [draft, setDraft] = useState(String(value));

  useEffect(() => {
    setDraft(String(value));
  }, [value]);

  const commit = () => {
    const parsed = Number(draft.replace(",", "."));
    if (Number.isFinite(parsed)) {
      const clamped = Math.min(max, Math.max(min, parsed));
      setDraft(String(clamped));
      if (clamped !== value) onCommit(clamped);
    } else {
      setDraft(String(value));
    }
  };

  return (
    <div className="mt-2.5 first:mt-0">
      <label className="text-sm font-semibold" htmlFor={id}>
        {label}
      </label>
      <input
        id={id}
        type="text"
        inputMode="decimal"
        value={draft}
        aria-describedby={`${id}-hint`}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit();
        }}
        step={step}
        className="mt-1.5 w-full rounded-md border border-line-strong bg-canvas px-2.5 py-1.5 font-mono text-sm text-ink focus:border-accent focus:ring-2 focus:ring-accent focus:outline-none"
      />
      <p id={`${id}-hint`} className="mt-1 text-sm text-muted">
        {hint}
      </p>
    </div>
  );
}

// `lang` dipasang pada tiap opsi supaya nama bahasa diucapkan dengan fonetik
// bahasanya sendiri, bukan fonetik bahasa UI yang sedang aktif.
const LANGUAGES: { value: Language; label: string; lang: Language }[] = [
  { value: "id", label: "Bahasa Indonesia", lang: "id" },
  { value: "en", label: "English", lang: "en" },
];

const TEMPERATURE_SOURCES: TempPreference[] = ["auto", "acpi", "lhm", "off"];

const FIELD =
  "mt-1.5 w-full rounded-md border border-line-strong bg-canvas px-2.5 py-1.5 text-sm text-ink transition-colors duration-[80ms] focus:border-accent focus:ring-2 focus:ring-accent focus:outline-none";

const ROW = "border-b border-line-muted px-3 py-3 last:border-b-0";

export function SettingsPanel({
  dict,
  settings,
  saveError,
  helper,
  onChange,
  onStartHelper,
}: Props) {
  const t = translator(dict, settings.language);
  const errorRef = useRef<HTMLParagraphElement>(null);

  // Pesan galat ada di dasar panel yang bisa digulir; tanpa ini pengguna
  // keyboard hanya mendengar "gagal disimpan" tanpa tahu di mana pesannya.
  useEffect(() => {
    if (saveError > 0) {
      errorRef.current?.scrollIntoView({ block: "nearest" });
    }
  }, [saveError]);

  const temperatureLabel: Record<TempPreference, string> = {
    auto: dict.settings.temperatureAuto,
    acpi: dict.settings.temperatureAcpi,
    lhm: dict.settings.temperatureLhm,
    off: dict.settings.temperatureOff,
  };

  const intervalLabel: Record<number, string> = {
    1: dict.settings.intervalFast,
    2: dict.settings.intervalBalanced,
    5: dict.settings.intervalLow,
  };

  return (
    <div className="flex flex-col">
      <div className={ROW}>
        <label className="text-sm font-semibold" htmlFor="setting-language">
          {dict.settings.language}
        </label>
        <select
          id="setting-language"
          className={FIELD}
          value={settings.language}
          onChange={(event) =>
            onChange({ language: event.target.value as Language })
          }
        >
          {LANGUAGES.map((option) => (
            <option key={option.value} value={option.value} lang={option.lang}>
              {option.label}
            </option>
          ))}
        </select>
      </div>

      <div className={ROW}>
        <label className="text-sm font-semibold" htmlFor="setting-interval">
          {dict.settings.interval}
        </label>
        <select
          id="setting-interval"
          className={FIELD}
          value={settings.intervalSecs}
          onChange={(event) =>
            onChange({ intervalSecs: Number(event.target.value) })
          }
        >
          {[1, 2, 5].map((seconds) => (
            <option key={seconds} value={seconds}>
              {intervalLabel[seconds]}
            </option>
          ))}
        </select>
      </div>

      <div className={ROW}>
        <label className="text-sm font-semibold" htmlFor="setting-temperature">
          {dict.settings.temperature}
        </label>
        <select
          id="setting-temperature"
          className={FIELD}
          aria-describedby="setting-temperature-note"
          value={settings.temperatureSource}
          onChange={(event) =>
            onChange({
              temperatureSource: event.target.value as TempPreference,
            })
          }
        >
          {TEMPERATURE_SOURCES.map((source) => (
            <option key={source} value={source}>
              {temperatureLabel[source]}
            </option>
          ))}
        </select>
        <p id="setting-temperature-note" className="mt-1.5 text-sm text-muted">
          {dict.settings.temperatureNote}
        </p>
      </div>

      <div className={ROW}>
        <label
          className="flex min-h-6 items-center gap-2.5 text-sm font-semibold"
          htmlFor="setting-start-minimized"
        >
          <input
            id="setting-start-minimized"
            type="checkbox"
            className="h-5 w-5 accent-accent"
            aria-describedby="setting-start-minimized-hint"
            checked={settings.startMinimized}
            onChange={(event) =>
              onChange({ startMinimized: event.target.checked })
            }
          />
          {dict.settings.startMinimized}
        </label>
        <p
          id="setting-start-minimized-hint"
          className="mt-1.5 text-sm text-muted"
        >
          {dict.settings.startMinimizedHint}
        </p>
      </div>

      <div className={ROW}>
        <label
          className="flex min-h-6 items-center gap-2.5 text-sm font-semibold"
          htmlFor="setting-driver"
        >
          <input
            id="setting-driver"
            type="checkbox"
            className="h-5 w-5 accent-accent"
            aria-describedby="setting-driver-note"
            checked={settings.useLhmDriver}
            onChange={(event) => onChange({ useLhmDriver: event.target.checked })}
          />
          {t("settings.driver")}
        </label>
        <p id="setting-driver-note" className="mt-1.5 text-sm text-muted">
          {t("settings.driverNote")}
        </p>
        {settings.useLhmDriver ? (
          <div className="mt-2" role="status">
            <p className="text-sm">
              {helper === null
                ? t("settings.helperUnknown")
                : !helper.found
                  ? t("settings.helperMissing")
                  : helper.running
                    ? helper.driverOk
                      ? t("settings.helperOk")
                      : t("settings.helperNoDriver")
                    : t("settings.helperStopped")}
            </p>
            {helper?.running ? (
              <p className="text-sm text-muted">
                {helper.fpsEnabled
                  ? t("settings.fpsOk")
                  : t("settings.fpsOff", { error: helper.fpsError ?? "—" })}
              </p>
            ) : null}
            {helper?.lastError ? (
              <p className="mt-1 text-sm text-danger">{helper.lastError}</p>
            ) : null}
            {helper && helper.found && !helper.running ? (
              <div className="mt-2">
                <Button onClick={onStartHelper}>{t("settings.helperStart")}</Button>
              </div>
            ) : null}
          </div>
        ) : null}
      </div>

      <div className={ROW}>
        <label
          className="flex min-h-6 items-center gap-2.5 text-sm font-semibold"
          htmlFor="setting-overlay"
        >
          <input
            id="setting-overlay"
            type="checkbox"
            className="h-5 w-5 accent-accent"
            aria-describedby="setting-overlay-note"
            checked={settings.overlayEnabled}
            onChange={(event) => onChange({ overlayEnabled: event.target.checked })}
          />
          {t("settings.overlay")}
        </label>
        <p id="setting-overlay-note" className="mt-1.5 text-sm text-muted">
          {t("settings.overlayNote")}
        </p>

        <label className="mt-2.5 block text-sm font-semibold" htmlFor="setting-overlay-corner">
          {t("settings.overlayCorner")}
        </label>
        <select
          id="setting-overlay-corner"
          className={FIELD}
          value={settings.overlayCorner}
          onChange={(event) => onChange({ overlayCorner: event.target.value as OverlayCorner })}
        >
          {CORNERS.map((corner) => (
            <option key={corner} value={corner}>
              {t(`p.corner.${corner}`)}
            </option>
          ))}
        </select>

        {(
          [
            ["overlayFps", "settings.overlayFps"],
            ["overlayLoad", "settings.overlayLoad"],
            ["overlayCpuTemp", "settings.overlayCpuTemp"],
            ["overlayGpuTemp", "settings.overlayGpuTemp"],
          ] as const
        ).map(([field, label]) => (
          <label
            key={field}
            className="mt-2 flex min-h-6 items-center gap-2.5 text-sm"
            htmlFor={`setting-${field}`}
          >
            <input
              id={`setting-${field}`}
              type="checkbox"
              className="h-5 w-5 accent-accent"
              checked={settings[field]}
              onChange={(event) =>
                onChange({ [field]: event.target.checked } as Partial<Settings>)
              }
            />
            {t(label)}
          </label>
        ))}
      </div>

      <div className={ROW}>
        <p className="mb-2 text-sm font-semibold">{t("settings.power")}</p>
        <NumberField
          id="setting-tariff"
          label={t("settings.tariff")}
          hint={t("settings.tariffHint")}
          value={settings.tariffPerKwh}
          min={0}
          max={1_000_000}
          step={1}
          onCommit={(value) => onChange({ tariffPerKwh: value })}
        />
        <div className="mt-2.5">
          <label className="text-sm font-semibold" htmlFor="setting-currency">
            {t("settings.currency")}
          </label>
          <select
            id="setting-currency"
            className={FIELD}
            value={settings.currency}
            onChange={(event) => onChange({ currency: event.target.value })}
          >
            {["IDR", "USD", "EUR", "MYR", "SGD"].map((code) => (
              <option key={code} value={code}>
                {code}
              </option>
            ))}
          </select>
        </div>
        <NumberField
          id="setting-other-watts"
          label={t("settings.otherWatts")}
          hint={t("settings.otherWattsHint")}
          value={settings.otherWatts}
          min={0}
          max={1000}
          step={1}
          onCommit={(value) => onChange({ otherWatts: value })}
        />
      </div>

      {saveError > 0 ? (
        // `key` membuat elemen dipasang ulang tiap kegagalan, sehingga
        // `role="alert"` mengumumkan ulang kegagalan kedua dan seterusnya.
        <p
          key={saveError}
          ref={errorRef}
          role="alert"
          className="m-3 rounded-md border border-danger/40 bg-danger/10 px-2.5 py-1.5 text-sm text-danger"
        >
          {dict.settings.saveError}
        </p>
      ) : null}
    </div>
  );
}
