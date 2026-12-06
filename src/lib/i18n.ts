import { extraEn, extraId } from "./i18nExtra";
import type { Language, Level, MetricKey } from "./types";

/**
 * Semua teks yang dilihat pengguna ada di sini. Rust hanya mengirim `reasonKey`,
 * jadi menambah bahasa berarti menambah satu objek di file ini.
 */

export type ReasonText = {
  title: string;
  advice: string;
};

export type Dictionary = {
  appName: string;
  tagline: string;
  /** Heading tak terlihat untuk grup baris metrik (navigasi per heading). */
  metricsHeading: string;
  level: Record<Level, string>;
  banner: Record<Level, string>;
  metric: Record<MetricKey, { label: string; why: string }>;
  reason: Record<string, ReasonText>;
  why: { title: string; empty: string };
  settings: {
    title: string;
    back: string;
    language: string;
    interval: string;
    intervalFast: string;
    intervalBalanced: string;
    intervalLow: string;
    temperature: string;
    temperatureAuto: string;
    temperatureAcpi: string;
    temperatureLhm: string;
    temperatureOff: string;
    temperatureNote: string;
    startMinimized: string;
    startMinimizedHint: string;
    saveError: string;
  };
  footer: {
    updated: (seconds: number) => string;
    tempSource: string;
    noTemp: string;
    lhm: string;
    helper: string;
    counter: string;
    acpi: string;
    nvml: string;
  };
  intro: {
    title: string;
    body: string;
    points: string[];
    dismiss: string;
    openSettings: string;
  };
  tray: { open: string; overlay: string; settings: string; quit: string };
  units: { free: string; of: string; threads: string };
  tooltip: { cpu: string; ram: string; noTemp: string; unknown: string };
  /** Teks fitur tambahan (kamus datar), lihat `i18nExtra.ts`. */
  x: Record<string, string>;
};

const id: Dictionary = {
  appName: "ArxseusMonitor",
  tagline: "Kesehatan komputer, tanpa angka rumit",
  metricsHeading: "Ringkasan metrik",
  level: {
    safe: "Aman",
    warn: "Waspada",
    danger: "Bahaya",
    unknown: "Menunggu data",
  },
  banner: {
    safe: "Semua bagian yang terpantau dalam batas aman.",
    warn: "Ada satu bagian yang perlu dipantau.",
    danger: "Ada bagian yang perlu ditangani sekarang.",
    unknown: "Data hardware belum terbaca.",
  },
  metric: {
    cpu: {
      label: "Beban CPU",
      why: "Otak komputer. Lonjakan sesaat normal; masalahnya kalau tinggi terus.",
    },
    ram: {
      label: "Memori (RAM)",
      why: "Ruang kerja aplikasi yang sedang aktif. Saat penuh, komputer jadi lambat karena beralih ke disk.",
    },
    disk: {
      label: "Ruang penyimpanan",
      why: "Windows butuh ruang kosong untuk bekerja. Saat terlalu penuh, penyimpanan melambat.",
    },
    cpuTemp: {
      label: "Suhu CPU",
      why: "Kalau terlalu panas, CPU menurunkan kecepatan sendiri agar aman.",
    },
    gpuTemp: {
      label: "Suhu kartu grafis",
      why: "GPU memanas saat game atau grafis berat. Panas berlebih menurunkan performa.",
    },
  },
  reason: {
    "cpu.ok": {
      title: "Beban CPU wajar.",
      advice: "Tidak ada tindakan yang diperlukan.",
    },
    "cpu.high": {
      title: "CPU cukup sibuk.",
      advice:
        "Tutup aplikasi yang tidak sedang dipakai kalau komputer terasa lambat.",
    },
    "cpu.critical": {
      title: "CPU bekerja sangat keras.",
      advice:
        "Tutup aplikasi berat, lalu periksa apakah ada proses yang tidak dikenal.",
    },
    "cpu.unavailable": {
      title: "Beban CPU belum terbaca.",
      advice: "Tunggu beberapa detik; bila tetap kosong, mulai ulang aplikasi.",
    },
    "ram.ok": {
      title: "Memori masih lega.",
      advice: "Tidak ada tindakan yang diperlukan.",
    },
    "ram.high": {
      title: "Memori hampir penuh.",
      advice: "Tutup tab browser atau aplikasi yang tidak dipakai.",
    },
    "ram.critical": {
      title: "Memori sangat penuh.",
      advice:
        "Simpan pekerjaan, tutup aplikasi, lalu mulai ulang komputer bila perlu.",
    },
    "ram.unavailable": {
      title: "Pemakaian memori belum terbaca.",
      advice: "Tunggu beberapa detik; bila tetap kosong, mulai ulang aplikasi.",
    },
    "disk.ok": {
      title: "Ruang penyimpanan masih cukup.",
      advice: "Tidak ada tindakan yang diperlukan.",
    },
    "disk.low": {
      title: "Ruang penyimpanan menipis.",
      advice: "Hapus file besar atau pindahkan ke drive lain.",
    },
    "disk.critical": {
      title: "Ruang penyimpanan hampir habis.",
      advice:
        "Segera kosongkan minimal 10% ruang agar Windows tidak melambat.",
    },
    "disk.unavailable": {
      title: "Ruang penyimpanan tidak terdeteksi.",
      advice: "Periksa apakah drive terpasang dengan benar.",
    },
    "temp.cpu.ok": {
      title: "Suhu CPU normal.",
      advice: "Tidak ada tindakan yang diperlukan.",
    },
    "temp.cpu.warm": {
      title: "CPU mulai hangat.",
      advice: "Pastikan ventilasi tidak tertutup dan kipas tidak berdebu.",
    },
    "temp.cpu.critical": {
      title: "CPU terlalu panas.",
      advice:
        "Hentikan tugas berat dan bersihkan kipas. Panas berlebih membuat komputer melambat.",
    },
    "temp.cpu.unavailable": {
      title: "Suhu CPU tidak terdeteksi di perangkat ini.",
      advice:
        "Windows tidak memberi suhu core tanpa driver. Aktifkan driver LibreHardwareMonitor di Pengaturan.",
    },
    "temp.gpu.ok": {
      title: "Suhu kartu grafis normal.",
      advice: "Tidak ada tindakan yang diperlukan.",
    },
    "temp.gpu.warm": {
      title: "Kartu grafis mulai hangat.",
      advice: "Kurangi pengaturan grafis berat atau beri jeda sejenak.",
    },
    "temp.gpu.critical": {
      title: "Kartu grafis terlalu panas.",
      advice:
        "Hentikan game atau aplikasi grafis berat, lalu periksa aliran udara di dalam casing.",
    },
    "temp.gpu.unavailable": {
      title: "Suhu kartu grafis tidak terdeteksi.",
      advice:
        "Tanpa kartu grafis NVIDIA, suhu ini memang tidak tersedia. Bukan tanda kerusakan.",
    },
  },
  why: {
    title: "Kenapa?",
    empty:
      "Data hardware belum terbaca. Tunggu beberapa detik; penjelasan tiap bagian akan muncul di sini.",
  },
  settings: {
    title: "Pengaturan",
    back: "Kembali",
    language: "Bahasa",
    interval: "Seberapa sering diperbarui",
    intervalFast: "Tiap 1 detik (paling cepat, sedikit lebih boros)",
    intervalBalanced: "Tiap 2 detik (seimbang)",
    intervalLow: "Tiap 5 detik (paling hemat)",
    temperature: "Sumber suhu CPU",
    temperatureAuto: "Otomatis",
    temperatureAcpi: "Windows (ACPI)",
    temperatureLhm: "LibreHardwareMonitor",
    temperatureOff: "Nonaktif",
    temperatureNote:
      "Tanpa driver, Windows hanya memberi perkiraan suhu. Suhu core akurat butuh driver LibreHardwareMonitor.",
    startMinimized: "Mulai tanpa jendela",
    startMinimizedHint:
      "Aplikasi langsung berjalan di system tray saat dibuka.",
    saveError: "Pengaturan gagal disimpan. Coba lagi.",
  },
  footer: {
    updated: (seconds) =>
      seconds < 1 ? "Baru saja diperbarui" : `Diperbarui ${seconds} detik lalu`,
    tempSource: "Sumber suhu",
    noTemp: "tidak tersedia",
    lhm: "LibreHardwareMonitor",
    helper: "LibreHardwareMonitor (driver)",
    counter: "Zona termal Windows (perkiraan)",
    acpi: "ACPI Windows",
    nvml: "NVML (GPU)",
  },
  intro: {
    title: "Selamat datang",
    body: "Kondisi PC diterjemahkan jadi tiga status sederhana.",
    points: [
      "Hijau aman, kuning waspada, merah perlu ditangani.",
      "Status berubah setelah kondisi bertahan beberapa detik.",
      "Tutup jendela, aplikasi tetap berjalan di tray.",
    ],
    dismiss: "Mengerti",
    openSettings: "Buka pengaturan",
  },
  tray: { open: "Buka", overlay: "Overlay game", settings: "Pengaturan", quit: "Keluar" },
  units: { free: "bebas", of: "dari", threads: "thread" },
  tooltip: {
    cpu: "CPU",
    ram: "RAM",
    noTemp: "Suhu CPU tidak terdeteksi",
    unknown: "Menunggu data hardware",
  },
  x: extraId,
};

const en: Dictionary = {
  appName: "ArxseusMonitor",
  tagline: "Computer health without the jargon",
  metricsHeading: "Metric summary",
  level: {
    safe: "Safe",
    warn: "Warning",
    danger: "Danger",
    unknown: "Waiting for data",
  },
  banner: {
    safe: "Everything being monitored is within safe limits.",
    warn: "One part needs watching.",
    danger: "One part needs attention now.",
    unknown: "Hardware data is not available yet.",
  },
  metric: {
    cpu: {
      label: "CPU load",
      why: "The computer's brain. Brief spikes are normal; sustained high load is the problem.",
    },
    ram: {
      label: "Memory (RAM)",
      why: "Workspace for active apps. When it's full, the PC slows down by using disk instead.",
    },
    disk: {
      label: "Storage space",
      why: "Windows needs free space to work. Low space slows storage and updates.",
    },
    cpuTemp: {
      label: "CPU temperature",
      why: "When it gets too hot, the CPU slows itself down to stay safe.",
    },
    gpuTemp: {
      label: "Graphics card temperature",
      why: "The GPU heats up during games or heavy graphics. Sustained heat hurts performance.",
    },
  },
  reason: {
    "cpu.ok": { title: "CPU load is normal.", advice: "Nothing to do." },
    "cpu.high": {
      title: "The CPU is fairly busy.",
      advice: "Close apps you are not using if the computer feels slow.",
    },
    "cpu.critical": {
      title: "The CPU is working very hard.",
      advice: "Close heavy apps, then check for processes you do not recognise.",
    },
    "cpu.unavailable": {
      title: "CPU load is not readable yet.",
      advice: "Wait a few seconds; if it stays empty, restart the app.",
    },
    "ram.ok": { title: "Memory is comfortable.", advice: "Nothing to do." },
    "ram.high": {
      title: "Memory is nearly full.",
      advice: "Close browser tabs or apps you are not using.",
    },
    "ram.critical": {
      title: "Memory is critically full.",
      advice: "Save your work, close apps, and restart the computer if needed.",
    },
    "ram.unavailable": {
      title: "Memory usage is not readable yet.",
      advice: "Wait a few seconds; if it stays empty, restart the app.",
    },
    "disk.ok": { title: "Storage space is sufficient.", advice: "Nothing to do." },
    "disk.low": {
      title: "Storage space is running low.",
      advice: "Delete large files or move them to another drive.",
    },
    "disk.critical": {
      title: "Storage space is almost full.",
      advice: "Free up at least 10% of the drive so Windows stays responsive.",
    },
    "disk.unavailable": {
      title: "Storage space is not detected.",
      advice: "Check that the drive is connected properly.",
    },
    "temp.cpu.ok": { title: "CPU temperature is normal.", advice: "Nothing to do." },
    "temp.cpu.warm": {
      title: "The CPU is getting warm.",
      advice: "Make sure vents are clear and fans are not dusty.",
    },
    "temp.cpu.critical": {
      title: "The CPU is too hot.",
      advice: "Stop heavy tasks and clean the fan. Overheating slows the computer.",
    },
    "temp.cpu.unavailable": {
      title: "CPU temperature is not available on this device.",
      advice:
        "Windows does not expose core temperature without a driver. Turn on the LibreHardwareMonitor driver in Settings.",
    },
    "temp.gpu.ok": { title: "GPU temperature is normal.", advice: "Nothing to do." },
    "temp.gpu.warm": {
      title: "The graphics card is getting warm.",
      advice: "Lower heavy graphics settings or take a short break.",
    },
    "temp.gpu.critical": {
      title: "The graphics card is too hot.",
      advice: "Stop games or heavy graphics apps and check airflow inside the case.",
    },
    "temp.gpu.unavailable": {
      title: "GPU temperature is not detected.",
      advice: "Without an NVIDIA card this reading is unavailable. Not a fault.",
    },
  },
  why: {
    title: "Why?",
    empty:
      "Hardware data is not readable yet. Wait a few seconds; an explanation for each part will appear here.",
  },
  settings: {
    title: "Settings",
    back: "Back",
    language: "Language",
    interval: "Refresh rate",
    intervalFast: "Every 1 second (fastest, slightly heavier)",
    intervalBalanced: "Every 2 seconds (balanced)",
    intervalLow: "Every 5 seconds (lightest)",
    temperature: "CPU temperature source",
    temperatureAuto: "Automatic",
    temperatureAcpi: "Windows (ACPI)",
    temperatureLhm: "LibreHardwareMonitor",
    temperatureOff: "Off",
    temperatureNote:
      "Without a driver, Windows only gives an estimate. Accurate core temperature needs the LibreHardwareMonitor driver.",
    startMinimized: "Start without a window",
    startMinimizedHint: "The app goes straight to the system tray when launched.",
    saveError: "Settings could not be saved. Please try again.",
  },
  footer: {
    updated: (seconds) =>
      seconds < 1 ? "Updated just now" : `Updated ${seconds}s ago`,
    tempSource: "Temperature source",
    noTemp: "unavailable",
    lhm: "LibreHardwareMonitor",
    helper: "LibreHardwareMonitor (driver)",
    counter: "Windows thermal zone (estimate)",
    acpi: "Windows ACPI",
    nvml: "NVML (GPU)",
  },
  intro: {
    title: "Welcome",
    body: "Your PC's condition, translated into three clear statuses.",
    points: [
      "Green is safe, yellow needs watching, red needs action.",
      "Statuses change only after a condition holds for a few seconds.",
      "Close the window and the app keeps running in the tray.",
    ],
    dismiss: "Got it",
    openSettings: "Open settings",
  },
  tray: { open: "Open", overlay: "Game overlay", settings: "Settings", quit: "Quit" },
  units: { free: "free", of: "of", threads: "threads" },
  tooltip: {
    cpu: "CPU",
    ram: "RAM",
    noTemp: "CPU temperature unavailable",
    unknown: "Waiting for hardware data",
  },
  x: extraEn,
};

export const dictionaries: Record<Language, Dictionary> = { id, en };

export function dictionary(language: Language): Dictionary {
  return dictionaries[language] ?? id;
}

export function locale(language: Language): string {
  return language === "id" ? "id-ID" : "en-US";
}

export function formatNumber(
  language: Language,
  value: number,
  digits = 1,
): string {
  return new Intl.NumberFormat(locale(language), {
    maximumFractionDigits: digits,
    minimumFractionDigits: 0,
  }).format(value);
}

export function formatPercent(language: Language, value: number): string {
  return `${formatNumber(language, value, 1)}%`;
}

export function formatTemperature(
  language: Language,
  celsius: number,
): string {
  return `${formatNumber(language, celsius, 1)} °C`;
}

export function formatBytes(language: Language, bytes: number): string {
  const gb = bytes / 1024 ** 3;
  if (gb >= 1) return `${formatNumber(language, gb, 1)} GB`;

  const mb = bytes / 1024 ** 2;
  return `${formatNumber(language, Math.max(mb, 0), 0)} MB`;
}
