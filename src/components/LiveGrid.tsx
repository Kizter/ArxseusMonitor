import { formatBytes, formatNumber, formatPercent } from "../lib/i18n";
import type { Translate } from "../lib/text";
import type { Language, Snapshot } from "../lib/types";
import { Row, Section } from "./ui";

type Props = { language: Language; snapshot: Snapshot; t: Translate };

/** Ukuran tambahan di ringkasan; baris yang datanya tidak ada tidak ditampilkan. */
export function LiveGrid({ language, snapshot, t }: Props) {
  const { gpu, cpu, power, battery, fps, fans } = snapshot;
  const rows: { label: string; value: string }[] = [];

  if (fps) rows.push({ label: t("live.fps"), value: `${formatNumber(language, fps.fps, 0)} · ${fps.process}` });
  if (gpu.loadPct !== null) rows.push({ label: t("live.gpuLoad"), value: formatPercent(language, gpu.loadPct) });
  if (gpu.vramUsedBytes !== null && gpu.vramTotalBytes !== null) {
    rows.push({
      label: t("live.vram"),
      value: `${formatBytes(language, gpu.vramUsedBytes)} ${t("units.of")} ${formatBytes(language, gpu.vramTotalBytes)}`,
    });
  }
  if (cpu.clockMhz !== null) rows.push({ label: t("live.cpuClock"), value: `${formatNumber(language, cpu.clockMhz, 0)} MHz` });
  if (power.totalW !== null) rows.push({ label: t("live.power"), value: `${formatNumber(language, power.totalW, 0)} W` });
  const rpm = fans.map((fan) => fan.rpm).filter((value): value is number => value !== null && value > 0);
  if (rpm.length > 0) rows.push({ label: t("live.fan"), value: `${formatNumber(language, Math.max(...rpm), 0)} RPM` });
  if (battery?.percent != null) {
    rows.push({
      label: t("live.battery"),
      value: `${battery.percent}% · ${battery.charging ? t("battery.charging") : battery.onAc ? t("battery.onAc") : t("battery.onBattery")}`,
    });
  }

  if (rows.length === 0) return null;

  return (
    <Section title={t("live.title")}>
      {rows.map((row) => (
        <Row key={row.label} label={row.label} value={row.value} />
      ))}
    </Section>
  );
}
