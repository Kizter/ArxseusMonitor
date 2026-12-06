import { useEffect, useRef, useState } from "react";

import { listSessions, startSession, stopSession } from "../lib/ipc";
import { formatNumber } from "../lib/i18n";
import { formatDuration, useTranslator } from "../lib/text";
import type { Language, Settings, SessionHeader, Snapshot } from "../lib/types";
import { useAsync } from "../lib/useAsync";
import { SessionReplay } from "./SessionReplay";
import { Button, Note, Row, Section } from "./ui";

type Props = {
  language: Language;
  snapshot: Snapshot | null;
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
  onOpenSettings: () => void;
};

export function GamePanel({ language, snapshot, settings, onChange, onOpenSettings }: Props) {
  const { t } = useTranslator(language);
  const sessions = useAsync(listSessions);
  const [openId, setOpenId] = useState<string | null>(null);

  const recording = snapshot?.session.recording ?? false;
  const wasRecording = useRef(recording);

  // Sesi baru disimpan di akhir rekaman: muat ulang daftar saat rekaman berhenti.
  useEffect(() => {
    if (wasRecording.current && !recording) sessions.reload();
    wasRecording.current = recording;
  }, [recording, sessions]);

  if (openId) {
    return (
      <SessionReplay
        key={openId}
        id={openId}
        language={language}
        tariffPerKwh={settings.tariffPerKwh}
        currency={settings.currency}
        onBack={() => setOpenId(null)}
        onDeleted={() => {
          setOpenId(null);
          sessions.reload();
        }}
      />
    );
  }

  const fps = snapshot?.fps ?? null;
  const helper = snapshot?.helper;
  const list: SessionHeader[] = sessions.data ?? [];
  const when = (ms: number) =>
    new Intl.DateTimeFormat(language === "id" ? "id-ID" : "en-US", {
      dateStyle: "medium",
      timeStyle: "short",
    }).format(new Date(ms));

  const toggle = async () => {
    if (recording) await stopSession();
    else await startSession();
    sessions.reload();
  };

  return (
    <div className="flex flex-col gap-3">
      <Section title={t("game.live")}>
        {fps ? (
          <>
            <p className="font-mono text-2xl font-semibold tabular-nums">
              {formatNumber(language, fps.fps, 0)} <span className="text-sm font-normal text-muted">FPS</span>
            </p>
            <Row mono={false} label={t("game.process")} value={fps.process} />
            <Row label={t("game.frameTime")} value={`${formatNumber(language, fps.frameMsAvg, 1)} ms`} />
            <Row label={t("game.frameP99")} value={`${formatNumber(language, fps.frameMsP99, 1)} ms`} />
          </>
        ) : (
          <Note level={helper?.running ? "unknown" : "warn"}>
            {helper?.running
              ? helper.fpsEnabled
                ? t("game.noGameNow")
                : t("game.fpsDisabled", { error: helper.fpsError ?? "—" })
              : t("game.needHelper")}
          </Note>
        )}
        {!helper?.running ? (
          <div className="mt-2">
            <Button onClick={onOpenSettings}>{t("game.openSettings")}</Button>
          </div>
        ) : null}
      </Section>

      <Section title={t("game.recording")}>
        <p role="status" className="text-sm">
          {recording
            ? t("game.recordingNow", {
                time: formatDuration(t, snapshot?.session.elapsedSecs ?? 0),
                game: snapshot?.session.game ?? t("game.unknownGame"),
              })
            : t("game.idle")}
        </p>
        <div className="mt-2 flex flex-wrap gap-2">
          <Button primary onClick={() => void toggle()} disabled={snapshot === null}>
            {recording ? t("game.stop") : t("game.start")}
          </Button>
        </div>
        <p className="mt-1 text-sm text-muted">{t("game.minLength")}</p>

        <label className="mt-3 flex min-h-6 items-center gap-2.5 text-sm font-semibold" htmlFor="auto-session">
          <input
            id="auto-session"
            type="checkbox"
            className="h-5 w-5 accent-accent"
            checked={settings.autoSession}
            onChange={(event) => onChange({ autoSession: event.target.checked })}
          />
          {t("game.auto")}
        </label>
        <p className="mt-1 text-sm text-muted">{t("game.autoHint")}</p>

        <label className="mt-3 flex min-h-6 items-center gap-2.5 text-sm font-semibold" htmlFor="overlay-toggle">
          <input
            id="overlay-toggle"
            type="checkbox"
            className="h-5 w-5 accent-accent"
            checked={settings.overlayEnabled}
            onChange={(event) => onChange({ overlayEnabled: event.target.checked })}
          />
          {t("game.overlay")}
        </label>
        <p className="mt-1 text-sm text-muted">{t("game.overlayHint")}</p>
      </Section>

      <Section title={t("game.sessions")}>
        {sessions.loading && !sessions.data ? <p className="text-sm text-muted">{t("common.loading")}</p> : null}
        {!sessions.loading && list.length === 0 ? <Note>{t("game.none")}</Note> : null}
        <ul className="flex flex-col gap-2">
          {list.map((item) => (
            <li
              key={item.id}
              className="flex items-center justify-between gap-3 border-b border-line-muted pb-2 last:border-b-0 last:pb-0"
            >
              <div className="min-w-0">
                <p className="text-sm font-semibold break-words">{item.game ?? t("game.unknownGame")}</p>
                <p className="text-sm text-muted">
                  {when(item.startedAt)} · {formatDuration(t, item.summary.durationSecs)}
                  {item.summary.avgFps !== null ? ` · ${formatNumber(language, item.summary.avgFps, 0)} FPS` : ""}
                </p>
              </div>
              <Button onClick={() => setOpenId(item.id)} ariaLabel={`${t("game.open")}: ${item.game ?? ""} ${when(item.startedAt)}`}>
                {t("game.open")}
              </Button>
            </li>
          ))}
        </ul>
        <p className="mt-2 text-sm text-muted">{t("game.storage")}</p>
      </Section>
    </div>
  );
}
