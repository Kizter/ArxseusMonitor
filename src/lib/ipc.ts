import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  DEFAULT_SETTINGS,
  type Answer,
  type AnalysisReport,
  type BatteryHealth,
  type CacheReport,
  type EnergyReport,
  type HelperStatus,
  type SessionFile,
  type SessionHeader,
  type Settings,
  type Snapshot,
  type SpeedResult,
  type Specs,
  type StorageScan,
  type TrayLabels,
} from "./types";

/**
 * Satu-satunya jembatan ke Rust. Di luar Tauri (mis. membuka URL Vite langsung)
 * fungsi ini mengembalikan nilai kosong, bukan data palsu.
 */
export function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getSnapshot(): Promise<Snapshot | null> {
  if (!inTauri()) return null;
  return invoke<Snapshot | null>("get_snapshot");
}

export async function getSettings(): Promise<Settings> {
  if (!inTauri()) return DEFAULT_SETTINGS;
  return invoke<Settings>("get_settings");
}

export async function saveSettings(settings: Settings): Promise<Settings> {
  if (!inTauri()) return settings;
  return invoke<Settings>("save_settings", { settings });
}

export async function configureTray(labels: TrayLabels): Promise<void> {
  if (!inTauri()) return;
  await invoke<void>("configure_tray", { labels });
}

export async function setTrayTooltip(text: string): Promise<void> {
  if (!inTauri()) return;
  await invoke<void>("set_tray_tooltip", { text });
}

export async function onSnapshot(
  handler: (snapshot: Snapshot) => void,
): Promise<UnlistenFn> {
  if (!inTauri()) return () => {};
  return listen<Snapshot>("snapshot", (event) => handler(event.payload));
}

export async function onOpenSettings(
  handler: () => void,
): Promise<UnlistenFn> {
  if (!inTauri()) return () => {};
  return listen("open-settings", () => handler());
}

export async function onSettingsChanged(
  handler: (settings: Settings) => void,
): Promise<UnlistenFn> {
  if (!inTauri()) return () => {};
  return listen<Settings>("settings-changed", (event) => handler(event.payload));
}

export async function onSpeedProgress(
  handler: (phase: string) => void,
): Promise<UnlistenFn> {
  if (!inTauri()) return () => {};
  return listen<string>("speedtest-progress", (event) => handler(event.payload));
}

// Pemindaian sesuai permintaan. Di luar Tauri semuanya `null` (bukan data palsu).

export async function getSpecs(): Promise<Specs | null> {
  if (!inTauri()) return null;
  return invoke<Specs>("get_specs");
}

export async function getStorageScan(): Promise<StorageScan | null> {
  if (!inTauri()) return null;
  return invoke<StorageScan>("get_storage_scan");
}

export async function getBatteryHealth(): Promise<BatteryHealth | null> {
  if (!inTauri()) return null;
  return invoke<BatteryHealth>("get_battery_health");
}

export async function getCacheReport(): Promise<CacheReport | null> {
  if (!inTauri()) return null;
  return invoke<CacheReport>("get_cache_report");
}

export async function openCacheFolder(key: string): Promise<void> {
  if (!inTauri()) return;
  await invoke<void>("open_cache_folder", { key });
}

export async function runSpeedTest(): Promise<SpeedResult | null> {
  if (!inTauri()) return null;
  return invoke<SpeedResult>("run_speed_test");
}

export async function getEnergy(): Promise<EnergyReport | null> {
  if (!inTauri()) return null;
  return invoke<EnergyReport>("get_energy");
}

export async function getAnalysis(): Promise<AnalysisReport | null> {
  if (!inTauri()) return null;
  return invoke<AnalysisReport | null>("get_analysis");
}

export async function askPc(question: string): Promise<Answer | null> {
  if (!inTauri()) return null;
  return invoke<Answer>("ask_pc", { question });
}

export async function listSessions(): Promise<SessionHeader[]> {
  if (!inTauri()) return [];
  return invoke<SessionHeader[]>("list_sessions");
}

export async function getSession(id: string): Promise<SessionFile | null> {
  if (!inTauri()) return null;
  return invoke<SessionFile>("get_session", { id });
}

export async function deleteSession(id: string): Promise<void> {
  if (!inTauri()) return;
  await invoke<void>("delete_session", { id });
}

export async function startSession(): Promise<boolean> {
  if (!inTauri()) return false;
  return invoke<boolean>("start_session");
}

export async function stopSession(): Promise<string | null> {
  if (!inTauri()) return null;
  return invoke<string | null>("stop_session");
}

export async function getHelperStatus(): Promise<HelperStatus | null> {
  if (!inTauri()) return null;
  return invoke<HelperStatus>("get_helper_status");
}

export async function startHelper(): Promise<void> {
  if (!inTauri()) return;
  await invoke<void>("start_helper");
}
