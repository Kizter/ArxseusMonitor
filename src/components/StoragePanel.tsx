import { getBatteryHealth, getCacheReport, getStorageScan, openCacheFolder } from "../lib/ipc";
import { formatBytes, formatNumber } from "../lib/i18n";
import { useTranslator } from "../lib/text";
import type { Language, Snapshot } from "../lib/types";
import { useAsync } from "../lib/useAsync";
import { Bar, Button, ErrorNote, Loading, Note, Pill, Row, Section } from "./ui";

type Props = { language: Language; snapshot: Snapshot | null };

export function StoragePanel({ language, snapshot }: Props) {
  const { t } = useTranslator(language);
  const storage = useAsync(getStorageScan);
  const battery = useAsync(getBatteryHealth);
  const cache = useAsync(getCacheReport);

  const scan = storage.data;
  const health = battery.data;
  const report = cache.data;
  const perf = snapshot?.perf ?? null;

  return (
    <div className="flex flex-col gap-3">
      <Section
        id="drives"
        title={t("storage.drives")}
        right={
          <Button onClick={storage.reload} disabled={storage.loading}>
            {storage.loading ? t("common.scanning") : t("storage.scan")}
          </Button>
        }
      >
        {storage.error ? <ErrorNote>{t("common.error", { error: storage.error })}</ErrorNote> : null}
        {storage.loading && !scan ? <Loading>{t("common.scanning")}</Loading> : null}
        {scan && scan.drives.length === 0 ? <Note>{t("common.notDetected")}</Note> : null}

        <ul className="flex flex-col gap-3">
          {scan?.drives.map((drive) => (
            <li key={drive.name} className="border-b border-line-muted pb-2.5 last:border-b-0 last:pb-0">
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <p className="text-sm font-semibold break-words">{drive.name}</p>
                  <p className="text-sm text-muted">
                    {t(`p.media.${drive.media}`)} · {t(`p.bus.${drive.bus}`)}
                    {drive.sizeBytes !== null ? ` · ${formatBytes(language, drive.sizeBytes)}` : ""}
                  </p>
                </div>
                <Pill level={drive.level} word={t(`level.${drive.level}`)} />
              </div>
              <p className="mt-1 text-sm">{t(`r.${drive.reasonKey}`)}</p>
              <div className="mt-1">
                <Row label={t("storage.windowsHealth")} value={t(`p.health.${drive.windowsHealth}`)} mono={false} />
                <Row label={t("storage.temp")} value={drive.tempC !== null ? `${formatNumber(language, drive.tempC, 0)} °C` : t("common.notRead")} />
                <Row label={t("storage.lifeLeft")} value={drive.lifeLeftPct !== null ? `${formatNumber(language, drive.lifeLeftPct, 0)}%` : t("common.notRead")} />
                <Row label={t("storage.hours")} value={drive.powerOnHours !== null ? `${drive.powerOnHours}` : t("common.notRead")} />
              </div>
            </li>
          ))}
        </ul>

        {scan?.notes.map((note) => (
          <p key={note} className="mt-2 text-sm text-muted">
            {t(`storage.note.${note}`)}
          </p>
        ))}
      </Section>

      <Section title={t("storage.volumes")}>
        {scan?.volumes.length === 0 ? <Note>{t("common.notDetected")}</Note> : null}
        <ul className="flex flex-col gap-2.5">
          {scan?.volumes.map((volume) => (
            <li key={volume.letter}>
              <div className="flex items-baseline justify-between gap-3">
                <span className="text-sm font-semibold">
                  {volume.letter}
                  {volume.label ? ` · ${volume.label}` : ""}
                </span>
                <Pill level={volume.level} word={t(`level.${volume.level}`)} />
              </div>
              <p className="text-sm text-muted">
                {t(`p.volume.${volume.kind}`)}
                {volume.fileSystem ? ` · ${volume.fileSystem}` : ""} · {formatBytes(language, volume.freeBytes)} {t("units.free")}{" "}
                {t("units.of")} {formatBytes(language, volume.totalBytes)}
              </p>
              <Bar pct={100 - volume.freePct} level={volume.level} />
            </li>
          ))}
        </ul>
      </Section>

      <Section
        title={t("battery.title")}
        right={
          <Button onClick={battery.reload} disabled={battery.loading}>
            {t("common.refresh")}
          </Button>
        }
      >
        {battery.loading && !health ? <Loading>{t("common.scanning")}</Loading> : null}
        {battery.error ? <ErrorNote>{t("common.error", { error: battery.error })}</ErrorNote> : null}
        {health && !health.present ? <Note>{t("battery.none")}</Note> : null}
        {health?.present ? (
          <div>
            <div className="flex items-start justify-between gap-3">
              <p className="text-sm">{t(`r.${health.reasonKey}`)}</p>
              <Pill level={health.level} word={t(`level.${health.level}`)} />
            </div>
            <Row label={t("battery.health")} value={health.healthPct !== null ? `${formatNumber(language, health.healthPct, 1)}%` : t("common.notRead")} />
            <Row label={t("battery.design")} value={health.designMwh !== null ? `${formatNumber(language, health.designMwh / 1000, 1)} Wh` : t("common.notRead")} />
            <Row label={t("battery.full")} value={health.fullMwh !== null ? `${formatNumber(language, health.fullMwh / 1000, 1)} Wh` : t("common.notRead")} />
            <Row label={t("battery.cycles")} value={health.cycleCount !== null ? `${health.cycleCount}` : t("common.notRead")} />
            <Row
              label={t("battery.now")}
              value={
                snapshot?.battery?.percent != null
                  ? `${snapshot.battery.percent}% · ${snapshot.battery.charging ? t("battery.charging") : snapshot.battery.onAc ? t("battery.onAc") : t("battery.onBattery")}`
                  : t("common.notRead")
              }
              mono={false}
            />
          </div>
        ) : null}
      </Section>

      <Section
        title={t("cache.title")}
        right={
          <Button onClick={cache.reload} disabled={cache.loading}>
            {cache.loading ? t("common.scanning") : t("cache.rescan")}
          </Button>
        }
      >
        <p className="mb-2 text-sm text-muted">{t("cache.intro")}</p>

        <p className="text-sm font-semibold">{t("cache.ram")}</p>
        {perf ? (
          <div className="mb-2">
            <Row label={t("cache.standby")} value={perf.standbyBytes !== null ? formatBytes(language, perf.standbyBytes) : t("common.notRead")} />
            <Row label={t("cache.systemCache")} value={perf.cacheBytes !== null ? formatBytes(language, perf.cacheBytes) : t("common.notRead")} />
            <Row label={t("cache.modified")} value={perf.modifiedBytes !== null ? formatBytes(language, perf.modifiedBytes) : t("common.notRead")} />
            <Row label={t("cache.free")} value={perf.freeBytes !== null ? formatBytes(language, perf.freeBytes) : t("common.notRead")} />
            <p className="mt-1 text-sm text-muted">{t("cache.ramNote")}</p>
          </div>
        ) : (
          <p className="mb-2 text-sm text-muted">{t("common.notRead")}</p>
        )}

        <p className="text-sm font-semibold">{t("cache.cpu")}</p>
        <p className="mb-2 text-sm text-muted">{t("cache.cpuNote")}</p>

        <p className="text-sm font-semibold">
          {t("cache.folders")}
          {report ? ` · ${formatBytes(language, report.totalBytes)}` : ""}
        </p>
        {cache.loading && !report ? <Loading>{t("common.scanning")}</Loading> : null}
        {cache.error ? <ErrorNote>{t("common.error", { error: cache.error })}</ErrorNote> : null}
        <ul className="mt-1">
          {report?.folders
            .filter((folder) => folder.exists)
            .map((folder) => (
              <li
                key={folder.key}
                className="flex items-center justify-between gap-3 border-b border-line-muted py-1 last:border-b-0"
              >
                <span className="min-w-0 text-sm">
                  {t(`cache.f.${folder.key}`)}
                  <span className="block font-mono text-sm text-muted">
                    {folder.truncated ? "≥ " : ""}
                    {formatBytes(language, folder.bytes)} · {folder.files}
                  </span>
                </span>
                <Button
                  onClick={() => void openCacheFolder(folder.key)}
                  ariaLabel={`${t("cache.open")}: ${t(`cache.f.${folder.key}`)}`}
                >
                  {t("cache.open")}
                </Button>
              </li>
            ))}
        </ul>
        <p className="mt-2 text-sm text-muted">{t("cache.noDelete")}</p>
      </Section>
    </div>
  );
}
