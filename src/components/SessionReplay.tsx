import { useState } from "react";

import { deleteSession, getSession } from "../lib/ipc";
import { formatNumber } from "../lib/i18n";
import { formatDuration, useTranslator } from "../lib/text";
import type { Language, SessionSample } from "../lib/types";
import { useAsync } from "../lib/useAsync";
import { LineChart } from "./Chart";
import { Button, ErrorNote, FindingList, formatMoney, Loading, Note, Row, Section } from "./ui";

type Props = {
  id: string;
  language: Language;
  tariffPerKwh: number;
  currency: string;
  onBack: () => void;
  onDeleted: () => void;
};

const series = (samples: SessionSample[], pick: (s: SessionSample) => number | null) =>
  samples.map(pick);

export function SessionReplay({ id, language, tariffPerKwh, currency, onBack, onDeleted }: Props) {
  const { t } = useTranslator(language);
  const state = useAsync(() => getSession(id));
  const [cursor, setCursor] = useState(0);
  const [confirming, setConfirming] = useState(false);

  const file = state.data;
  if (state.loading && !file) return <Loading>{t("common.loading")}</Loading>;
  if (state.error) return <ErrorNote>{t("common.error", { error: state.error })}</ErrorNote>;
  if (!file) return <Note>{t("common.outsideApp")}</Note>;

  const { summary, samples } = file;
  const index = Math.min(cursor, Math.max(0, samples.length - 1));
  const at = samples[index];
  const num = (value: number | null | undefined, unit = "", digits = 0) =>
    value === null || value === undefined ? t("common.notRead") : `${formatNumber(language, value, digits)}${unit}`;

  const remove = async () => {
    await deleteSession(id);
    onDeleted();
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Button onClick={onBack}>{t("game.back")}</Button>
        {confirming ? (
          <>
            <Button onClick={() => void remove()}>{t("game.confirmDelete")}</Button>
            <Button onClick={() => setConfirming(false)}>{t("common.cancel")}</Button>
          </>
        ) : (
          <Button onClick={() => setConfirming(true)}>{t("game.delete")}</Button>
        )}
      </div>

      <Section title={`${file.game ?? t("game.unknownGame")} · ${new Intl.DateTimeFormat(language === "id" ? "id-ID" : "en-US", { dateStyle: "medium", timeStyle: "short" }).format(new Date(file.startedAt))}`}>
        <Row label={t("game.duration")} value={formatDuration(t, summary.durationSecs)} mono={false} />
        <Row label={t("game.avgFps")} value={num(summary.avgFps, "", 1)} />
        <Row label={t("game.minMaxFps")} value={summary.minFps !== null && summary.maxFps !== null ? `${num(summary.minFps)} / ${num(summary.maxFps)}` : t("common.notRead")} />
        <Row label={t("game.low1")} value={num(summary.low1Fps, "", 1)} />
        <Row label={t("game.stutter")} value={`${summary.stutterCount}`} />
        <Row label={t("game.avgCpu")} value={num(summary.avgCpu, "%", 0)} />
        <Row label={t("game.avgGpu")} value={num(summary.avgGpu, "%", 0)} />
        <Row label={t("game.maxTemps")} value={`${num(summary.maxCpuTemp, " °C")} / ${num(summary.maxGpuTemp, " °C")}`} />
        <Row label={t("game.peakRam")} value={num(summary.peakRamPct, "%", 0)} />
        <Row
          label={t("game.energy")}
          value={
            summary.energyWh !== null
              ? `${formatNumber(language, summary.energyWh, 1)} Wh · ${formatMoney(language, (summary.energyWh / 1000) * tariffPerKwh, currency)}`
              : t("common.notRead")
          }
        />
        {!file.hasFps ? (
          <div className="mt-2">
            <Note level="warn">{t("game.noFpsNote")}</Note>
          </div>
        ) : null}
      </Section>

      <Section title={t("game.insights")}>
        <FindingList findings={file.insights} t={t} />
      </Section>

      <Section title={t("game.replay")}>
        <label htmlFor="scrubber" className="text-sm font-semibold">
          {t("game.scrub")}
        </label>
        <input
          id="scrubber"
          type="range"
          min={0}
          max={Math.max(0, samples.length - 1)}
          value={index}
          onChange={(event) => setCursor(Number(event.target.value))}
          className="mt-1 w-full accent-accent"
          aria-valuetext={t("game.scrubAt", { t: formatDuration(t, at?.t ?? 0) })}
        />

        {at ? (
          <div className="mt-2 mb-3">
            <p className="text-sm font-semibold">
              {t("game.scrubAt", { t: formatDuration(t, at.t) })}
            </p>
            <Row label="FPS" value={num(at.fps, "", 0)} />
            <Row label="CPU" value={`${num(at.cpu, "%")} · ${num(at.cpuTemp, " °C")}`} />
            <Row label="GPU" value={`${num(at.gpu, "%")} · ${num(at.gpuTemp, " °C")}`} />
            <Row label="RAM" value={num(at.ram, "%")} />
            <Row label={t("game.power")} value={num(at.totalW, " W")} />
          </div>
        ) : null}

        <p className="mt-1 text-sm font-semibold">FPS</p>
        <LineChart
          ariaLabel={t("game.chartFps")}
          cursor={index}
          series={[{ label: "FPS", color: "var(--color-accent)", values: series(samples, (s) => s.fps) }]}
        />

        <p className="mt-3 text-sm font-semibold">{t("game.chartTemps")}</p>
        <LineChart
          ariaLabel={t("game.chartTemps")}
          cursor={index}
          unit="°C"
          yMax={100}
          series={[
            { label: "CPU", color: "var(--color-warn)", values: series(samples, (s) => s.cpuTemp) },
            { label: "GPU", color: "var(--color-danger)", dash: "4 3", values: series(samples, (s) => s.gpuTemp) },
          ]}
        />

        <p className="mt-3 text-sm font-semibold">{t("game.chartLoad")}</p>
        <LineChart
          ariaLabel={t("game.chartLoad")}
          cursor={index}
          unit="%"
          yMax={100}
          series={[
            { label: "CPU", color: "var(--color-warn)", values: series(samples, (s) => s.cpu) },
            { label: "GPU", color: "var(--color-accent)", dash: "4 3", values: series(samples, (s) => s.gpu) },
            { label: "RAM", color: "var(--color-safe)", dash: "1 3", values: series(samples, (s) => s.ram) },
          ]}
        />
      </Section>
    </div>
  );
}
