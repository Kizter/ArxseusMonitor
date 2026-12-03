/** Cermin dari `src-tauri/src/monitor/model.rs` dan `src-tauri/src/settings.rs`. */

export type Level = "safe" | "warn" | "danger" | "unknown";

export type Metric = {
  value: number | null;
  unit: string;
  level: Level;
  reasonKey: string;
};

export type MetricKey = "cpu" | "ram" | "disk" | "cpuTemp" | "gpuTemp";

export type Metrics = Record<MetricKey, Metric>;

export type DeviceInfo = {
  cpuBrand: string | null;
  cpuCores: number | null;
  gpuName: string | null;
  ramUsedBytes: number | null;
  ramTotalBytes: number | null;
  uptimeSecs: number | null;
};

export type DiskView = {
  name: string;
  mount: string;
  totalBytes: number;
  freeBytes: number;
  freePct: number;
};

export type TempSource = "helper" | "lhm" | "counter" | "acpi" | "nvml";

export type CpuExtra = {
  powerW: number | null;
  clockMhz: number | null;
  maxCorePct: number | null;
};

export type GpuView = {
  loadPct: number | null;
  vramUsedBytes: number | null;
  vramTotalBytes: number | null;
  vramPct: number | null;
  clockMhz: number | null;
  powerW: number | null;
  fanPct: number | null;
};

export type PowerCoverage = "full" | "components" | "partial" | "none";

export type PowerView = {
  cpuW: number | null;
  gpuW: number | null;
  batteryW: number | null;
  otherW: number | null;
  totalW: number | null;
  coverage: PowerCoverage;
};

export type FanView = { name: string; rpm: number | null; pct: number | null };

export type BatteryView = {
  percent: number | null;
  charging: boolean;
  onAc: boolean;
  minutesLeft: number | null;
  dischargeW: number | null;
};

export type FpsView = {
  process: string;
  fps: number;
  frameMsAvg: number;
  frameMsP99: number;
};

export type ProcessView = {
  name: string;
  count: number;
  ramBytes: number;
  cpuPct: number;
};

export type PerfView = {
  diskBusyPct: number | null;
  diskQueue: number | null;
  committedPct: number | null;
  pagesPerSec: number | null;
  cacheBytes: number | null;
  standbyBytes: number | null;
  modifiedBytes: number | null;
  freeBytes: number | null;
};

export type HelperView = {
  running: boolean;
  driverOk: boolean;
  fpsEnabled: boolean;
  fpsError: string | null;
};

export type SessionStatus = {
  recording: boolean;
  elapsedSecs: number;
  game: string | null;
  auto: boolean;
};

export type Snapshot = {
  at: number;
  overall: Level;
  metrics: Metrics;
  device: DeviceInfo;
  disks: DiskView[];
  cpuTempSource: TempSource | null;
  intervalMs: number;
  cpu: CpuExtra;
  gpu: GpuView;
  power: PowerView;
  fans: FanView[];
  battery: BatteryView | null;
  fps: FpsView | null;
  processes: ProcessView[];
  perf: PerfView | null;
  helper: HelperView;
  session: SessionStatus;
};

export type Language = "id" | "en";

export type TempPreference = "auto" | "acpi" | "lhm" | "off";

export type OverlayCorner = "tl" | "tr" | "bl" | "br";

export type Settings = {
  language: Language;
  intervalSecs: number;
  temperatureSource: TempPreference;
  startMinimized: boolean;
  introSeen: boolean;
  useLhmDriver: boolean;
  overlayEnabled: boolean;
  overlayCorner: OverlayCorner;
  overlayFps: boolean;
  overlayCpuTemp: boolean;
  overlayGpuTemp: boolean;
  overlayLoad: boolean;
  tariffPerKwh: number;
  currency: string;
  otherWatts: number;
  autoSession: boolean;
};

export type TrayLabels = {
  open: string;
  overlay: string;
  settings: string;
  quit: string;
};

export const DEFAULT_SETTINGS: Settings = {
  language: "id",
  intervalSecs: 2,
  temperatureSource: "auto",
  startMinimized: false,
  introSeen: false,
  useLhmDriver: false,
  overlayEnabled: false,
  overlayCorner: "tr",
  overlayFps: true,
  overlayCpuTemp: true,
  overlayGpuTemp: true,
  overlayLoad: true,
  tariffPerKwh: 1444.7,
  currency: "IDR",
  otherWatts: 30,
  autoSession: true,
};

export const METRIC_ORDER: MetricKey[] = [
  "cpu",
  "ram",
  "disk",
  "cpuTemp",
  "gpuTemp",
];

export const LEVEL_RANK: Record<Level, number> = {
  unknown: 0,
  safe: 1,
  warn: 2,
  danger: 3,
};

/** Metrik terburuk — dipakai untuk memilih panel "Kenapa?" pertama. */
export function worstMetric(metrics: Metrics): MetricKey {
  let worst: MetricKey | null = null;

  for (const key of METRIC_ORDER) {
    if (metrics[key].level === "unknown") continue;
    if (
      worst === null ||
      LEVEL_RANK[metrics[key].level] > LEVEL_RANK[metrics[worst].level]
    ) {
      worst = key;
    }
  }

  return worst ?? "cpu";
}

// ---------------------------------------------------------------- temuan

/** Satu temuan dari Rust: kunci kalimat + parameter angkanya. */
export type Finding = {
  key: string;
  level: Level;
  params: Record<string, unknown>;
};

export type Bottleneck = {
  verdict: string;
  level: Level;
  confidence: number;
  evidence: Finding[];
  actions: string[];
};

export type PerfAnalysis = {
  score: number;
  level: Level;
  findings: Finding[];
  actions: string[];
  windowSecs: number;
};

export type AnalysisReport = {
  performance: PerfAnalysis;
  bottleneck: Bottleneck;
  historySecs: number;
};

export type Answer = {
  intent: string;
  level: Level;
  headline: string;
  headlineParams: Record<string, unknown>;
  findings: Finding[];
  actions: string[];
};

// ------------------------------------------------------------ spesifikasi

export type Specs = {
  system: {
    manufacturer: string | null;
    model: string | null;
    systemType: string | null;
    form: "desktop" | "laptop" | "other" | null;
  };
  os: {
    name: string | null;
    version: string | null;
    build: string | null;
    architecture: string | null;
  };
  cpu: {
    name: string | null;
    manufacturer: string | null;
    cores: number | null;
    threads: number | null;
    maxClockMhz: number | null;
    l2CacheKb: number | null;
    l3CacheKb: number | null;
    socket: string | null;
  }[];
  board: {
    manufacturer: string | null;
    product: string | null;
    version: string | null;
  };
  bios: { vendor: string | null; version: string | null; date: string | null };
  memory: {
    totalBytes: number | null;
    modules: {
      slot: string | null;
      capacityBytes: number | null;
      speedMhz: number | null;
      kind: string | null;
      formFactor: string | null;
      manufacturer: string | null;
      partNumber: string | null;
    }[];
  };
  gpus: {
    name: string | null;
    vramBytesReported: number | null;
    driverVersion: string | null;
    resolution: string | null;
    refreshHz: number | null;
  }[];
  disks: {
    model: string | null;
    sizeBytes: number | null;
    interface: string | null;
  }[];
  network: {
    name: string | null;
    connection: string | null;
    speedMbps: number | null;
  }[];
  errors: string[];
};

// -------------------------------------------- penyimpanan, baterai, cache

export type DriveHealth = {
  name: string;
  media: "ssd" | "hdd" | "scm" | "unknown";
  bus: "nvme" | "sata" | "usb" | "other";
  sizeBytes: number | null;
  windowsHealth: "healthy" | "warning" | "unhealthy" | "unknown";
  predictsFailure: boolean;
  tempC: number | null;
  lifeLeftPct: number | null;
  powerOnHours: number | null;
  level: Level;
  reasonKey: string;
};

export type VolumeView = {
  letter: string;
  label: string | null;
  fileSystem: string | null;
  kind: "local" | "removable" | "network" | "optical" | "other";
  totalBytes: number;
  freeBytes: number;
  freePct: number;
  level: Level;
};

export type StorageScan = {
  at: number;
  drives: DriveHealth[];
  volumes: VolumeView[];
  notes: string[];
};

export type BatteryHealth = {
  at: number;
  present: boolean;
  name: string | null;
  manufacturer: string | null;
  designMwh: number | null;
  fullMwh: number | null;
  healthPct: number | null;
  cycleCount: number | null;
  level: Level;
  reasonKey: string;
};

export type CacheFolder = {
  key: string;
  path: string;
  exists: boolean;
  bytes: number;
  files: number;
  truncated: boolean;
};

export type CacheReport = { folders: CacheFolder[]; totalBytes: number };

// ----------------------------------------------------------- jaringan, daya

export type SpeedResult = {
  at: number;
  server: string;
  latencyMs: number | null;
  jitterMs: number | null;
  downloadMbps: number | null;
  uploadMbps: number | null;
  error: "no_curl" | "offline" | null;
};

export type EnergyReport = {
  currentW: number | null;
  todayKwh: number;
  weekKwh: number;
  monthKwh: number;
  sessionKwh: number;
  sessionAvgW: number | null;
  todayCost: number;
  weekCost: number;
  monthCost: number;
  projectedMonthKwh: number | null;
  projectedMonthCost: number | null;
  tariffPerKwh: number;
  currency: string;
  daily: { date: string; kwh: number }[];
};

// ------------------------------------------------------------- sesi game

export type SessionSample = {
  t: number;
  fps: number | null;
  p99Ms: number | null;
  cpu: number | null;
  maxCore: number | null;
  gpu: number | null;
  ram: number | null;
  vram: number | null;
  cpuTemp: number | null;
  gpuTemp: number | null;
  cpuW: number | null;
  gpuW: number | null;
  totalW: number | null;
};

export type SessionSummary = {
  durationSecs: number;
  avgFps: number | null;
  minFps: number | null;
  maxFps: number | null;
  low1Fps: number | null;
  stutterCount: number;
  avgCpu: number | null;
  avgGpu: number | null;
  maxCpuTemp: number | null;
  maxGpuTemp: number | null;
  peakRamPct: number | null;
  avgWatts: number | null;
  energyWh: number | null;
};

export type SessionHeader = {
  id: string;
  startedAt: number;
  endedAt: number;
  game: string | null;
  auto: boolean;
  hasFps: boolean;
  summary: SessionSummary;
};

export type SessionFile = SessionHeader & {
  insights: Finding[];
  samples: SessionSample[];
};

// ---------------------------------------------------------------- helper

export type HelperStatus = {
  found: boolean;
  running: boolean;
  driverOk: boolean;
  fpsEnabled: boolean;
  fpsError: string | null;
  lastError: string | null;
};
