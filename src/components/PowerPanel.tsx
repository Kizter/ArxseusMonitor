import { useEffect, useRef, useState } from "react";

import { getEnergy } from "../lib/ipc";
import { formatNumber } from "../lib/i18n";
import { useTranslator } from "../lib/text";
import { useMounted } from "../lib/useAsync";
import type { EnergyReport, Language, Snapshot } from "../lib/types";
import { BarChart } from "./Chart";
import { Button, formatMoney, Loading, Note, Row, Section } from "./ui";

type Props = {
  language: Language;
  snapshot: Snapshot | null;
  onOpenSettings: () => void;
};

const REFRESH_MS = 10_000;

export function PowerPanel({ language, snapshot, onOpenSettings }: Props) {
  const { t } = useTranslator(language);
  const [report, setReport] = useState<EnergyReport | null>(null);
  const [asked, setAsked] = useState(false);
  const lastFetch = useRef(0);
  const mounted = useMounted();

  const at = snapshot?.at ?? 0;
  useEffect(() => {
    const now = Date.now();
    if (now - lastFetch.current < REFRESH_MS) return;
    lastFetch.current = now;

    void getEnergy().then((next) => {
      if (!mounted.current) return;
      setAsked(true);
      if (next) setReport(next);
    });
  }, [at, mounted]);

  const power = snapshot?.power;
  const watts = (value: number | null | undefined) =>
    value === null || value === undefined ? t("common.notRead") : `${formatNumber(language, value, 1)} W`;

  if (!report && !asked) return <Loading>{t("common.loading")}</Loading>;
  if (!report) return <Note>{t("common.outsideApp")}</Note>;

  const money = (amount: number) => formatMoney(language, amount, report.currency);
  const kwh = (value: number) => `${formatNumber(language, value, 2)} kWh`;

  return (
    <div className="flex flex-col gap-3">
      <Section title={t("power.now")}>
        <p className="font-mono text-2xl font-semibold tabular-nums">{watts(power?.totalW)}</p>
        <p className="mb-2 text-sm text-muted">{t(`power.coverage.${power?.coverage ?? "none"}`)}</p>
        <Row label={t("power.cpu")} value={watts(power?.cpuW)} />
        <Row label={t("power.gpu")} value={watts(power?.gpuW)} />
        {power?.batteryW != null ? <Row label={t("power.battery")} value={watts(power.batteryW)} /> : null}
        {power?.otherW != null ? <Row label={t("power.other")} value={`${watts(power.otherW)} ${t("power.estimate")}`} /> : null}
        {power?.coverage === "none" ? (
          <div className="mt-2">
            <Note level="warn">{t("power.needHelper")}</Note>
          </div>
        ) : null}
      </Section>

      <Section title={t("power.usage")}>
        <Row label={t("power.today")} value={`${kwh(report.todayKwh)} · ${money(report.todayCost)}`} />
        <Row label={t("power.week")} value={`${kwh(report.weekKwh)} · ${money(report.weekCost)}`} />
        <Row label={t("power.month")} value={`${kwh(report.monthKwh)} · ${money(report.monthCost)}`} />
        <Row
          label={t("power.projected")}
          value={
            report.projectedMonthKwh !== null && report.projectedMonthCost !== null
              ? `${kwh(report.projectedMonthKwh)} · ${money(report.projectedMonthCost)}`
              : t("common.notRead")
          }
        />
        <Row
          label={t("power.session")}
          value={`${kwh(report.sessionKwh)}${report.sessionAvgW !== null ? ` · ${formatNumber(language, report.sessionAvgW, 0)} W` : ""}`}
        />
      </Section>

      <Section title={t("power.daily")}>
        <BarChart
          values={report.daily.map((day) => day.kwh)}
          labels={report.daily.map((day) => day.date)}
          ariaLabel={t("power.dailyAria")}
        />
      </Section>

      <Section title={t("power.tariff")}>
        <Row label={t("power.tariffRate")} value={`${money(report.tariffPerKwh)} / kWh`} />
        <p className="mt-1 mb-2 text-sm text-muted">{t("power.limits")}</p>
        <Button onClick={onOpenSettings}>{t("power.editTariff")}</Button>
      </Section>
    </div>
  );
}
