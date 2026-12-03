import { useEffect, useRef, useState } from "react";

import { getAnalysis } from "../lib/ipc";
import { formatBytes, formatNumber, formatPercent } from "../lib/i18n";
import { useTranslator } from "../lib/text";
import { useMounted } from "../lib/useAsync";
import type { AnalysisReport, Language, Snapshot } from "../lib/types";
import { ActionList, Bar, FindingList, Loading, Note, Pill, Row, Section } from "./ui";

type Props = { language: Language; snapshot: Snapshot | null };

/** Analisis dihitung ulang paling sering tiap 5 detik, mengikuti event snapshot. */
const REFRESH_MS = 5000;

export function AnalysisPanel({ language, snapshot }: Props) {
  const { t } = useTranslator(language);
  const [report, setReport] = useState<AnalysisReport | null>(null);
  const [asked, setAsked] = useState(false);
  const lastFetch = useRef(0);
  const mounted = useMounted();

  const at = snapshot?.at ?? 0;
  useEffect(() => {
    if (at === 0) return;
    const now = Date.now();
    if (now - lastFetch.current < REFRESH_MS) return;
    lastFetch.current = now;

    void getAnalysis().then((next) => {
      if (!mounted.current) return;
      setAsked(true);
      if (next) setReport(next);
    });
  }, [at, mounted]);

  if (!report) {
    return asked ? <Note>{t("common.outsideApp")}</Note> : <Loading>{t("common.loading")}</Loading>;
  }

  const { performance, bottleneck } = report;
  const perf = snapshot?.perf ?? null;
  const fans = snapshot?.fans ?? [];
  const processes = snapshot?.processes ?? [];
  const byRam = [...processes].sort((a, b) => b.ramBytes - a.ramBytes).slice(0, 5);
  const byCpu = [...processes]
    .filter((p) => p.cpuPct > 0)
    .sort((a, b) => b.cpuPct - a.cpuPct)
    .slice(0, 5);

  return (
    <div className="flex flex-col gap-3">
      <Section title={t("analysis.performance")}>
        <div className="flex items-center justify-between gap-3">
          <p className="font-mono text-2xl font-semibold tabular-nums">
            {performance.score}
            <span className="text-sm font-normal text-muted"> / 100</span>
          </p>
          <Pill level={performance.level} word={t(`level.${performance.level}`)} />
        </div>
        <Bar pct={performance.score} level={performance.level} />
        <p className="mt-1 mb-2 text-sm text-muted">
          {t("analysis.window", { secs: report.historySecs })}
        </p>
        <FindingList findings={performance.findings} t={t} />
        <ActionList actions={performance.actions} t={t} />
      </Section>

      <Section title={t("analysis.bottleneck")}>
        <div className="flex items-start justify-between gap-3">
          <p className="text-base font-semibold">{t(`v.${bottleneck.verdict}.title`)}</p>
          <Pill level={bottleneck.level} word={t(`level.${bottleneck.level}`)} />
        </div>
        <p className="mt-1 text-sm text-muted">{t(`v.${bottleneck.verdict}.why`)}</p>
        {bottleneck.verdict !== "unknown" ? (
          <p className="mt-1 text-sm">
            {t("analysis.confidence", { pct: bottleneck.confidence })}
          </p>
        ) : null}
        {bottleneck.evidence.length > 0 ? (
          <div className="mt-2.5 border-t border-line-muted pt-2.5">
            <p className="mb-1 text-sm font-semibold">{t("analysis.evidence")}</p>
            <FindingList findings={bottleneck.evidence} t={t} />
          </div>
        ) : null}
        <ActionList actions={bottleneck.actions} t={t} />
      </Section>

      <Section title={t("analysis.liveSystem")}>
        <Row
          label={t("analysis.diskBusy")}
          value={perf?.diskBusyPct != null ? formatPercent(language, perf.diskBusyPct) : t("common.notRead")}
        />
        <Row
          label={t("analysis.diskQueue")}
          value={perf?.diskQueue != null ? formatNumber(language, perf.diskQueue, 0) : t("common.notRead")}
        />
        <Row
          label={t("analysis.committed")}
          value={perf?.committedPct != null ? formatPercent(language, perf.committedPct) : t("common.notRead")}
        />
        <Row
          label={t("analysis.cpuClock")}
          value={snapshot?.cpu.clockMhz != null ? `${formatNumber(language, snapshot.cpu.clockMhz, 0)} MHz` : t("common.notRead")}
        />
        <Row
          label={t("analysis.coreMax")}
          value={snapshot?.cpu.maxCorePct != null ? formatPercent(language, snapshot.cpu.maxCorePct) : t("common.notRead")}
        />
      </Section>

      <Section title={t("analysis.fans")}>
        {fans.length === 0 && snapshot?.gpu.fanPct == null ? (
          <Note>{snapshot?.helper.running ? t("analysis.noFans") : t("analysis.fansNeedHelper")}</Note>
        ) : null}
        {snapshot?.gpu.fanPct != null ? (
          <Row label={t("analysis.gpuFan")} value={`${formatNumber(language, snapshot.gpu.fanPct, 0)}%`} />
        ) : null}
        {fans.map((fan) => (
          <Row
            key={fan.name}
            mono
            label={fan.name}
            value={fan.rpm !== null ? `${formatNumber(language, fan.rpm, 0)} RPM` : t("common.notRead")}
          />
        ))}
      </Section>

      <Section title={t("analysis.topRam")}>
        {byRam.length === 0 ? <Note>{t("common.notRead")}</Note> : null}
        {byRam.map((process) => (
          <Row
            key={process.name}
            mono={false}
            label={process.count > 1 ? `${process.name} ×${process.count}` : process.name}
            value={formatBytes(language, process.ramBytes)}
          />
        ))}
      </Section>

      <Section title={t("analysis.topCpu")}>
        {byCpu.length === 0 ? <Note>{t("analysis.cpuIdle")}</Note> : null}
        {byCpu.map((process) => (
          <Row
            key={process.name}
            mono={false}
            label={process.count > 1 ? `${process.name} ×${process.count}` : process.name}
            value={formatPercent(language, process.cpuPct)}
          />
        ))}
      </Section>
    </div>
  );
}
