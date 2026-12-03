import { useState } from "react";

import { getSpecs } from "../lib/ipc";
import { formatBytes, formatNumber } from "../lib/i18n";
import { useTranslator } from "../lib/text";
import type { Language, Snapshot, Specs } from "../lib/types";
import { useAsync } from "../lib/useAsync";
import { Button, ErrorNote, Loading, Note, Row, Section } from "./ui";

type Props = { language: Language; snapshot: Snapshot | null };

const DASH = "—";

function show(value: string | number | null | undefined): string {
  return value === null || value === undefined || value === "" ? DASH : String(value);
}

/** KB → "512 KB" / "32 MB". */
function cacheSize(language: Language, kb: number | null): string {
  if (kb === null) return DASH;
  return kb >= 1024 ? `${formatNumber(language, kb / 1024, 1)} MB` : `${kb} KB`;
}

function ghz(language: Language, mhz: number | null): string {
  return mhz === null ? DASH : `${formatNumber(language, mhz / 1000, 2)} GHz`;
}

/** Susun spesifikasi sebagai teks polos untuk disalin ke forum/penjual. */
function specsToText(
  specs: Specs,
  language: Language,
  vramBytes: (index: number) => number | null,
  t: (key: string) => string,
): string {
  const lines: string[] = [];
  const line = (label: string, value: string) => lines.push(`${label}: ${value}`);

  line(t("specs.model"), [specs.system.manufacturer, specs.system.model].filter(Boolean).join(" ") || DASH);
  line(t("specs.os"), [specs.os.name, specs.os.version, specs.os.architecture].filter(Boolean).join(" ") || DASH);
  specs.cpu.forEach((cpu) => {
    line(
      t("specs.cpu"),
      `${show(cpu.name)} · ${show(cpu.cores)}C/${show(cpu.threads)}T · ${ghz(language, cpu.maxClockMhz)} · L2 ${cacheSize(language, cpu.l2CacheKb)} · L3 ${cacheSize(language, cpu.l3CacheKb)}`,
    );
  });
  line(t("specs.board"), [specs.board.manufacturer, specs.board.product].filter(Boolean).join(" ") || DASH);
  line(t("specs.bios"), [specs.bios.vendor, specs.bios.version, specs.bios.date].filter(Boolean).join(" ") || DASH);
  line(t("specs.ram"), specs.memory.totalBytes !== null ? formatBytes(language, specs.memory.totalBytes) : DASH);
  specs.memory.modules.forEach((module) => {
    line(
      `  ${show(module.slot)}`,
      [
        module.capacityBytes !== null ? formatBytes(language, module.capacityBytes) : null,
        module.kind,
        module.speedMhz !== null ? `${module.speedMhz} MHz` : null,
        module.manufacturer,
        module.partNumber,
      ]
        .filter(Boolean)
        .join(" "),
    );
  });
  specs.gpus.forEach((gpu, index) => {
    const vram = vramBytes(index);
    line(t("specs.gpu"), `${show(gpu.name)}${vram !== null ? ` · ${formatBytes(language, vram)}` : ""} · ${show(gpu.driverVersion)}`);
  });
  specs.disks.forEach((disk) => {
    line(t("specs.disk"), `${show(disk.model)} · ${disk.sizeBytes !== null ? formatBytes(language, disk.sizeBytes) : DASH}`);
  });
  return lines.join("\n");
}

export function SpecsPanel({ language, snapshot }: Props) {
  const { t } = useTranslator(language);
  const state = useAsync(getSpecs);
  const [copied, setCopied] = useState(false);
  const specs = state.data;

  // VRAM akurat dari NVML (GPU pertama) menggantikan `AdapterRAM` WMI yang
  // dibatasi 4 GB.
  const vramFor = (index: number): number | null => {
    if (index === 0 && snapshot?.gpu.vramTotalBytes) return snapshot.gpu.vramTotalBytes;
    return specs?.gpus[index]?.vramBytesReported ?? null;
  };

  const copy = async () => {
    if (!specs) return;
    try {
      await navigator.clipboard.writeText(specsToText(specs, language, vramFor, t));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
    }
  };

  if (state.loading && !specs) return <Loading>{t("common.loading")}</Loading>;
  if (state.error) return <ErrorNote>{t("common.error", { error: state.error })}</ErrorNote>;
  if (!specs) return <Note>{t("common.outsideApp")}</Note>;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap gap-2">
        <Button primary onClick={() => void copy()}>
          {copied ? t("specs.copied") : t("specs.copy")}
        </Button>
        <Button onClick={state.reload} disabled={state.loading}>
          {t("common.refresh")}
        </Button>
      </div>

      <Section title={t("specs.system")}>
        <Row mono={false} label={t("specs.model")} value={[specs.system.manufacturer, specs.system.model].filter(Boolean).join(" ") || DASH} />
        <Row mono={false} label={t("specs.form")} value={specs.system.form ? t(`p.form.${specs.system.form}`) : DASH} />
        <Row mono={false} label={t("specs.os")} value={[specs.os.name, specs.os.architecture].filter(Boolean).join(" ") || DASH} />
        <Row label={t("specs.osVersion")} value={[specs.os.version, specs.os.build ? `(${specs.os.build})` : null].filter(Boolean).join(" ") || DASH} />
      </Section>

      <Section title={t("specs.cpu")}>
        {specs.cpu.length === 0 ? <Note>{t("common.notDetected")}</Note> : null}
        {specs.cpu.map((cpu, index) => (
          <div key={`${cpu.name}-${index}`}>
            <Row mono={false} label={t("specs.name")} value={show(cpu.name)} />
            <Row label={t("specs.coresThreads")} value={`${show(cpu.cores)} / ${show(cpu.threads)}`} />
            <Row label={t("specs.maxClock")} value={ghz(language, cpu.maxClockMhz)} />
            <Row label={t("specs.cacheL2")} value={cacheSize(language, cpu.l2CacheKb)} />
            <Row label={t("specs.cacheL3")} value={cacheSize(language, cpu.l3CacheKb)} />
            <Row label={t("specs.socket")} value={show(cpu.socket)} />
          </div>
        ))}
      </Section>

      <Section title={t("specs.boardBios")}>
        <Row mono={false} label={t("specs.board")} value={[specs.board.manufacturer, specs.board.product].filter(Boolean).join(" ") || DASH} />
        <Row mono={false} label={t("specs.bios")} value={[specs.bios.vendor, specs.bios.version].filter(Boolean).join(" ") || DASH} />
        <Row label={t("specs.biosDate")} value={show(specs.bios.date)} />
      </Section>

      <Section title={t("specs.ram")}>
        <Row label={t("specs.total")} value={specs.memory.totalBytes !== null ? formatBytes(language, specs.memory.totalBytes) : DASH} />
        {specs.memory.modules.length === 0 ? <Note>{t("specs.noModules")}</Note> : null}
        {specs.memory.modules.map((module, index) => (
          <Row
            key={`${module.slot}-${index}`}
            mono={false}
            label={show(module.slot)}
            value={
              [
                module.capacityBytes !== null ? formatBytes(language, module.capacityBytes) : null,
                module.kind,
                module.speedMhz !== null ? `${module.speedMhz} MHz` : null,
                module.manufacturer,
                module.partNumber,
              ]
                .filter(Boolean)
                .join(" · ") || DASH
            }
          />
        ))}
      </Section>

      <Section title={t("specs.gpu")}>
        {specs.gpus.length === 0 ? <Note>{t("common.notDetected")}</Note> : null}
        {specs.gpus.map((gpu, index) => {
          const vram = vramFor(index);
          return (
            <div key={`${gpu.name}-${index}`}>
              <Row mono={false} label={t("specs.name")} value={show(gpu.name)} />
              <Row
                label={t("specs.vram")}
                value={vram !== null ? formatBytes(language, vram) : DASH}
              />
              <Row label={t("specs.driver")} value={show(gpu.driverVersion)} />
              <Row
                label={t("specs.display")}
                value={gpu.resolution ? `${gpu.resolution}${gpu.refreshHz ? ` @ ${gpu.refreshHz} Hz` : ""}` : DASH}
              />
            </div>
          );
        })}
      </Section>

      <Section title={t("specs.disk")}>
        {specs.disks.length === 0 ? <Note>{t("common.notDetected")}</Note> : null}
        {specs.disks.map((disk, index) => (
          <Row
            key={`${disk.model}-${index}`}
            mono={false}
            label={show(disk.model)}
            value={[disk.sizeBytes !== null ? formatBytes(language, disk.sizeBytes) : null, disk.interface].filter(Boolean).join(" · ") || DASH}
          />
        ))}
      </Section>

      <Section title={t("specs.network")}>
        {specs.network.length === 0 ? <Note>{t("common.notDetected")}</Note> : null}
        {specs.network.map((nic, index) => (
          <Row
            key={`${nic.name}-${index}`}
            mono={false}
            label={show(nic.connection ?? nic.name)}
            value={nic.speedMbps !== null ? `${nic.speedMbps} Mbps` : DASH}
          />
        ))}
      </Section>

      <Note>{t("specs.privacy")}</Note>
      {specs.errors.length > 0 ? (
        <details className="text-sm text-muted">
          <summary className="cursor-pointer">{t("specs.errors", { count: specs.errors.length })}</summary>
          <ul className="mt-1 list-disc pl-5 font-mono">
            {specs.errors.map((error) => (
              <li key={error}>{error}</li>
            ))}
          </ul>
        </details>
      ) : null}
    </div>
  );
}
