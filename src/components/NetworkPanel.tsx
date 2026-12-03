import { useEffect, useState } from "react";

import { onSpeedProgress, runSpeedTest } from "../lib/ipc";
import { formatNumber } from "../lib/i18n";
import { useTranslator } from "../lib/text";
import type { Language, SpeedResult } from "../lib/types";
import { Button, ErrorNote, Loading, Note, Row, Section } from "./ui";

type Props = { language: Language };

// Hasil terakhir bertahan selama aplikasi hidup, walau pengguna pindah tab.
let lastResult: SpeedResult | null = null;

export function NetworkPanel({ language }: Props) {
  const { t } = useTranslator(language);
  const [result, setResult] = useState<SpeedResult | null>(lastResult);
  const [phase, setPhase] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let disposed = false;
    void onSpeedProgress((next) => setPhase(next)).then((unlisten) => {
      if (disposed) unlisten();
      else stop = unlisten;
    });
    return () => {
      disposed = true;
      stop?.();
    };
  }, []);

  const running = phase !== null;

  const start = async () => {
    setFailure(null);
    setPhase("latency");
    try {
      const next = await runSpeedTest();
      if (next) {
        lastResult = next;
        setResult(next);
      }
    } catch (reason) {
      setFailure(String(reason));
    } finally {
      setPhase(null);
    }
  };

  const value = (number: number | null, unit: string, digits = 1) =>
    number === null ? t("common.notRead") : `${formatNumber(language, number, digits)} ${unit}`;

  return (
    <div className="flex flex-col gap-3">
      <Section title={t("net.title")}>
        <p className="mb-2 text-sm text-muted">{t("net.intro")}</p>
        <Button primary onClick={() => void start()} disabled={running}>
          {running ? t("net.running") : t("net.start")}
        </Button>
        {running ? (
          <div className="mt-2">
            <Loading>{t(`net.phase.${phase}`)}</Loading>
          </div>
        ) : null}
        {failure ? (
          <div className="mt-2">
            <ErrorNote>{t("common.error", { error: failure })}</ErrorNote>
          </div>
        ) : null}
      </Section>

      {result ? (
        <Section title={t("net.result")}>
          {result.error ? (
            <ErrorNote>{t(`net.error.${result.error}`)}</ErrorNote>
          ) : null}
          <Row label={t("net.download")} value={value(result.downloadMbps, "Mbps")} />
          <Row label={t("net.upload")} value={value(result.uploadMbps, "Mbps")} />
          <Row label={t("net.latency")} value={value(result.latencyMs, "ms")} />
          <Row label={t("net.jitter")} value={value(result.jitterMs, "ms")} />
          <Row label={t("net.server")} value={result.server} />
          <Row
            label={t("net.when")}
            value={new Intl.DateTimeFormat(language === "id" ? "id-ID" : "en-US", {
              dateStyle: "medium",
              timeStyle: "short",
            }).format(new Date(result.at))}
          />
        </Section>
      ) : (
        <Note>{t("net.none")}</Note>
      )}

      <Note>{t("net.honesty")}</Note>
    </div>
  );
}
