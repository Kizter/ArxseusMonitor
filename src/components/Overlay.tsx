import { useEffect, useState } from "react";

import { getSettings, getSnapshot, onSettingsChanged, onSnapshot } from "../lib/ipc";
import { formatNumber } from "../lib/i18n";
import { DEFAULT_SETTINGS, type Settings, type Snapshot } from "../lib/types";

/**
 * Isi jendela overlay game. Jendelanya transparan, selalu di atas, dan tembus
 * klik (diatur Rust). Teks tetap berlabel ("FPS", "CPU", "GPU") dan memakai latar
 * semi-gelap supaya terbaca di atas game apa pun.
 *
 * Teks di sini sengaja berbahasa netral (singkatan) sehingga tidak butuh i18n.
 */
export function Overlay() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);

  useEffect(() => {
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";

    let disposed = false;
    const stops: (() => void)[] = [];

    void (async () => {
      const [initialSnapshot, initialSettings] = await Promise.all([getSnapshot(), getSettings()]);
      if (disposed) return;
      if (initialSnapshot) setSnapshot(initialSnapshot);
      setSettings(initialSettings);

      const a = await onSnapshot((next) => setSnapshot(next));
      const b = await onSettingsChanged((next) => setSettings(next));
      if (disposed) {
        a();
        b();
      } else {
        stops.push(a, b);
      }
    })();

    return () => {
      disposed = true;
      stops.forEach((stop) => stop());
    };
  }, []);

  const language = settings.language;
  const n = (value: number | null | undefined, unit: string) =>
    value === null || value === undefined ? "—" : `${formatNumber(language, value, 0)}${unit}`;

  const rows: { label: string; value: string }[] = [];
  if (settings.overlayFps) {
    rows.push({
      label: "FPS",
      value: snapshot?.fps
        ? `${formatNumber(language, snapshot.fps.fps, 0)} · ${formatNumber(language, snapshot.fps.frameMsAvg, 1)} ms`
        : "—",
    });
  }
  if (settings.overlayLoad) {
    rows.push({
      label: "CPU / GPU",
      value: `${n(snapshot?.metrics.cpu.value, "%")} / ${n(snapshot?.gpu.loadPct, "%")}`,
    });
  }
  if (settings.overlayCpuTemp) rows.push({ label: "CPU", value: n(snapshot?.metrics.cpuTemp.value, " °C") });
  if (settings.overlayGpuTemp) rows.push({ label: "GPU", value: n(snapshot?.metrics.gpuTemp.value, " °C") });
  if (rows.length === 0) rows.push({ label: "FPS", value: "—" });

  return (
    <div
      className="m-0 inline-block min-w-[200px] rounded-md px-3 py-2 font-mono text-sm leading-snug"
      style={{ background: "rgba(13,17,23,0.72)", color: "#e6edf3", textShadow: "0 1px 2px #000" }}
    >
      {rows.map((row) => (
        <div key={row.label} className="flex justify-between gap-4">
          <span style={{ color: "#8b949e" }}>{row.label}</span>
          <span className="font-semibold tabular-nums">{row.value}</span>
        </div>
      ))}
    </div>
  );
}
