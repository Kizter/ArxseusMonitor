# ArxseusMonitor — Desain Aplikasi Monitor Kesehatan Hardware

> Dokumen desain untuk gelar karya. Divalidasi melalui sesi brainstorming (Understanding Lock: 13 November 2026).
> Status: **tervalidasi** — siap diturunkan menjadi rencana implementasi.
> Revisi 3 Desember 2026: cakupan fitur ditambah dan batasan §3 diamandemen (D30–D39,
> lihat §12). Alasan: permintaan pemilik proyek agar fitur kontribusi dipertahankan,
> bukan di-revert.
> Revisi 4 Desember 2026: tab "Tanya PC" dihapus karena tumpang tindih dengan tab
> Analisis (D40), dan tata letak jendela dibuat responsif untuk mode penuh.
> Revisi 5 Desember 2026: deadlock saat mengaktifkan overlay pertama kali
> diperbaiki (command async + penjadwalan thread lain); driver LHM diblokir
> Windows Defender di mesin uji sehingga suhu core lewat helper tidak terbaca.

---

## 1. Ringkasan

Aplikasi desktop Windows yang memantau kesehatan hardware dan **menerjemahkan metrik teknis menjadi status yang dipahami orang awam**. Permukaan utama tetap ikon system tray (jawaban cepat) dan jendela detail (penjelasan + tindakan); jendela detail kini punya tujuh tab (ringkasan, spesifikasi, penyimpanan, analisis, daya, game, jaringan) dan satu permukaan opsional overlay game.

- **Stack:** Tauri v2, Rust, React + TypeScript + Vite + Tailwind CSS
- **Platform:** Windows 10/11, satu mesin, satu pengguna
- **Deadline aplikasi:** 4 Desember 2026 (laporan & sidang menyusul)
- **Metode:** Prototype / Iterative

### Rumusan masalah

Pengguna awam melihat angka hardware (78 °C, RAM 93%) tetapi tidak tahu apakah angka itu berbahaya atau tidak. Aplikasi monitoring yang ada menampilkan data mentah untuk pengguna teknis, bukan keputusan untuk pengguna awam.

### Klaim yang harus dibuktikan

Status terjemahan (aman / waspada / bahaya + saran tindakan) membuat pengguna awam **lebih cepat dan lebih tepat** menilai kondisi komputernya dibandingkan tampilan angka mentah.

---

## 2. Target user & responden

| Peran | Siapa |
|---|---|
| Pengguna | Pengguna komputer non-teknis |
| Responden uji | ±8 mahasiswa non-IT + ±5 keluarga non-teknis (±13 orang) |
| Bahasa pengujian | Indonesia (EN tersedia di aplikasi, tidak diuji) |

---

## 3. Batasan & non-goals

**Batasan:** Windows 10/11 · aplikasi utama tanpa admin · tanpa driver kernel sendiri · tanpa jaringan untuk pemantauan · tanpa database · satu pengguna.

**Pengecualian yang disetujui (3 Des 2026, pemilik proyek):** empat batasan/non-goal
dan satu keputusan MVP diamandemen, bukan dilanggar diam-diam. Semua tetap opt-in
dan tidak ada yang berjalan di latar belakang tanpa tindakan pengguna.

| Butir lama | Amandemen | Dasar |
|---|---|---|
| tanpa admin · tanpa driver kernel | Aplikasi utama tetap tanpa elevasi. **Helper C#/.NET terpisah** hanya dijalankan setelah pengguna menyalakannya di Pengaturan; UAC muncul saat itu dan setiap aplikasi dibuka selama setelan aktif. Helper memakai driver LibreHardwareMonitor untuk suhu core/kipas/daya dan ETW untuk FPS | D30 |
| tanpa jaringan | Pemantauan tetap 0 request. **Tes kecepatan manual** (tombol) memakai `curl.exe` anak proses ke `speed.cloudflare.com` (±25 MB unduh + ±10 MB unggah). Tidak ada request otomatis; runtime WebView2 tetap 2 koneksi TLS | D32 |
| non-goal: overlay game | **Overlay game opt-in**: jendela transparan, selalu di atas, tembus klik, hanya FPS/suhu/beban | D37 |
| non-goal: histori jangka panjang/database | **Riwayat terbatas, JSON polos**: energi 400 hari (D34) dan satu berkas per sesi game (D35). Riwayat metrik tetap 240 sampel **di memori**; tidak ada mesin database | D33–D35 |
| MVP tanpa baterai (D19) | **Baterai best-effort** lewat `ROOT\WMI` tanpa admin; desktop → tidak ada baterai, bukan galat | D38 |

**Non-goals (eksplisit):** fan control · overclocking · benchmark CPU/GPU (tes
kecepatan jaringan bukan benchmark hardware) · cloud/akun/login · auto-update ·
mobile/Linux/macOS · autostart Windows · tema terang · lebih dari 2 bahasa ·
pembersih cache (aplikasi hanya melaporkan dan membuka folder, D36).

---

## 4. Non-functional requirements

| Aspek | Target |
|---|---|
| CPU aplikasi (idle) | < 2% pada mesin 4-core, dengan helper/overlay/tes kecepatan **mati** (default). Thread `perf-wmi` tetap berjalan tiap 4 detik; beban akhir harus diukur ulang |
| RAM aplikasi | < 150 MB (working set) |
| Ukuran installer | < 15 MB, termasuk helper .NET Framework 4.7.2 bila dibangun |
| Waktu buka | < 2 detik sampai tray siap |
| Interval update | 2 detik (sysinfo), 5 detik (suhu/WMI), 4 detik (perf WMI); dapat diubah 1/2/5 detik |
| Hak akses | Aplikasi utama **tanpa elevasi**. Helper driver hanya berjalan bila pengguna menyalakannya; UAC muncul saat itu dan setiap aplikasi dibuka selama setelan aktif (D30) |
| Jaringan | **Pemantauan:** 0 request dari kode aplikasi (backend Rust + frontend). **Tes kecepatan:** hanya saat tombol ditekan, lewat `curl.exe` ke `speed.cloudflare.com` (D32). Runtime WebView2 tetap membuka 2 koneksi TLS ke Microsoft saat start — di luar kendali konfigurasi, terukur di `docs/jaringan.md` |
| Privasi | Semua data tetap di mesin. Tidak ada telemetri, akun, cloud, atau unggahan otomatis; satu-satunya unggahan adalah paket uji kecepatan yang dipicu pengguna |
| Penyimpanan | JSON polos di `%APPDATA%\ArxseusMonitor\`: `settings.json`, `energy.json`, `sessions\<id>.json`, status helper. **Tanpa database** (D20, D34, D35) |
| Reliabilitas | Demo 30 menit tanpa crash; sensor hilang, helper mati, atau tes kecepatan gagal tidak menjatuhkan aplikasi |
| Instance | Single instance (D24) |
| Fitur opsional | Helper (D30), overlay (D37), tes kecepatan (D32), dan sesi otomatis (D35) **mati secara default**; semuanya bisa dimatikan kembali tanpa restart data |

---

## 5. Success criteria (terukur)

| # | Kriteria | Target |
|---|---|---|
| 1 | Fungsional | CPU, RAM, disk, suhu (best-effort), status kesehatan tampil; tray + jendela detail; 30 menit tanpa crash |
| 2 | Akurasi | CPU/RAM/disk selisih < 5% vs Task Manager/HWiNFO, dicatat per-metrik |
| 3 | Usability | SUS ≥ 68 |
| 4 | Pemahaman (klaim inti) | ≥ 80% responden menjawab benar "apakah PC ini sehat?" dalam < 10 detik, dibandingkan tampilan angka mentah |
| 5 | Transparansi | Sensor tidak tersedia → pesan eksplisit, bukan 0 °C |
| 6 | Akademik | Tabel black-box, rekap SUS per responden, bukti screenshot |
| 7 | Fitur tambahan (Des 2026) | Setiap fitur yang di-approve punya skenario black-box dan bukti; helper/overlay/tes kecepatan/sesi otomatis **mati secara default**; NFR §4 diukur ulang pada build final |

Catatan (D27): kriteria 3 (SUS) dan 4 (pemahaman) **tidak diukur** karena uji
responden dilewati. Yang dilaporkan: black-box (`docs/black-box.md`), soak
(`docs/soak-test.md`), aksesibilitas (`docs/a11y.md`), dan akurasi vs Task
Manager. Instrumen uji pemahaman tetap tersedia di `docs/responden.md` bila
nanti diperlukan.

Catatan kriteria 7 (D39): fitur tambahan dari kontribusi Desember 2026
**disetujui pemilik proyek** dan dipertahankan, bukan di-revert. Konsekuensinya
batasan §3 diamandemen (D30–D38) dan dokumen ini wajib menjadi sumber kebenaran
untuk fitur tersebut. Verifikasi minimum: `cargo test`, clippy, `npm run lint`,
skenario black-box baru, dan pengukuran ulang startup/working set/CPU idle.

Catatan kriteria 2 (16 Nov, `docs/akurasi.md`): terhadap counter Windows yang
jadi basis perhitungan, median selisih **CPU 0,3%** (beban tetap), **RAM 0,2%**,
**disk 0,1%** — lulus target < 5%. Dua hal yang harus ditulis di laporan:

1. Acuan diotomasi adalah counter Windows, bukan GUI Task Manager. Pada beban
   yang sama, `% Processor Utility` (basis angka CPU Task Manager) terukur 82,8%
   saat `% Processor Time` dan aplikasi ~52%. Aplikasi memakai basis `Time` yang
   sama dengan `sysinfo`; jadi pada CPU yang ter-turbo, angka aplikasi tampak
   lebih rendah daripada Task Manager karena perbedaan definisi, bukan galat.
2. Pada idle selisih **relatif** membesar (median 28,1%) karena kedua nilai
   kecil (5-13%) dan jendela 2 detik tidak identik; selisih absolutnya median
   2,80 poin. Bukti akurasi CPU karena itu diambil pada beban tetap.

---

## 6. Arsitektur

Satu arah data, empat lapisan:

```
[ Sensor Providers ] → [ Aggregator ] → [ Health Engine ] → [ Tray + UI ]
```

- **Rust sebagai sumber kebenaran.** Background task polling → agregasi → hitung status → `emit` satu payload bertipe ke frontend. Tray dikelola Rust, tetap akurat walau jendela ditutup.
- **Frontend hanya merender.** Tidak ada polling dari sisi webview (menghindari throttle WebView2 saat hidden).
- **Provider boleh gagal sendiri-sendiri.** `PartialMetrics` dengan semua field `Option`; yang gagal ditandai "tidak tersedia", bukan error.

### Provider sensor

| Provider | Sumber | Data | Catatan |
|---|---|---|---|
| `SysinfoProvider` | crate `sysinfo` | CPU load, RAM, disk, network, uptime, proses | wajib, selalu tersedia |
| `ThermalWmiProvider` | WMI `MSAcpi_ThermalZoneTemperature` | suhu sistem | best-effort, tanpa admin |
| `ThermalCounterProvider` | PDH `\Thermal Zone Information\Temperature` | suhu zona ACPI | alternatif tanpa admin; hanya perkiraan, bukan suhu core (D31) |
| `NvmlProvider` | crate `nvml-wrapper` | suhu, VRAM, daya, kipas GPU | hanya mesin NVIDIA |
| `LhmWmiProvider` | WMI `root\LibreHardwareMonitor` | suhu core, fan, voltase | hanya jika LHM berjalan |
| `HelperProvider` | helper C#/.NET + LibreHardwareMonitorLib + ETW | suhu core, kipas, daya CPU, FPS | opt-in, UAC sekali saat dinyalakan (D30) |
| `PerfCounter` | WMI performance counters | disk sibuk/antrean, committed, standby, cache | thread terpisah tiap 4 detik |

Suhu core CPU tanpa driver **tidak dapat diandalkan** di Windows. Karena itu
strategi suhu bersifat berlapis: aplikasi tetap berfungsi penuh tanpa helper,
memakai zona termal sebagai perkiraan, dan diperkaya bila helper/LHM tersedia.
Pembacaan yang tidak mungkin (mis. 0 °C) ditolak dan ditandai "tidak tersedia".

Pembaca **on-demand** (tidak ikut polling, hanya saat tab dibuka atau tombol
ditekan): spesifikasi (`hwinfo/specs.rs`), kesehatan drive/volume
(`hwinfo/storage.rs`), kesehatan baterai (`hwinfo/battery.rs`), ukuran cache
(`hwinfo/cache.rs`), dan tes kecepatan (`hwinfo/netspeed.rs`).

### Struktur folder

```
ArxseusMonitor/
├─ DESIGN.md
├─ AGENTS.md
├─ package.json
├─ src/                        # React + TS + Vite + Tailwind
│  ├─ App.tsx
│  ├─ components/              # TabBar, panel per tab, Overlay, komponen UI
│  └─ lib/                     # ipc.ts, types.ts, i18n.ts, i18nExtra.ts, text.ts
├─ src-tauri/
│  ├─ Cargo.toml
│  ├─ tauri.conf.json
│  ├─ capabilities/default.json
│  ├─ helper/README.txt        # resource wajib ada walau helper belum dibangun
│  └─ src/
│     ├─ main.rs               # bootstrap
│     ├─ lib.rs                # builder, plugin single instance, commands
│     ├─ runtime.rs            # tray, jendela, overlay, command IPC
│     ├─ analysis.rs           # riwayat 240 sampel, bottleneck, analisis kinerja
│     ├─ energy.rs             # integrasi daya → kWh + biaya listrik
│     ├─ session.rs            # rekaman sesi game + analisis
│     ├─ health.rs             # ambang batas + status
│     ├─ settings.rs
│     ├─ monitor/              # poller.rs, model.rs
│     ├─ sensors/              # trait SensorProvider + implementasi provider
│     └─ hwinfo/               # specs, storage, battery, cache, netspeed, perf
├─ helper/                     # sumber helper C#/.NET (dibangun ke src-tauri/helper)
│  ├─ build.ps1
│  └─ ArxseusHelper/
└─ docs/                       # bukti pengujian + instrumen + alat PowerShell
```

---

## 7. Model data & Health Engine

```ts
type Level = "safe" | "warn" | "danger" | "unknown";
type Metric = { value: number | null; unit: string; level: Level; reasonKey: string };
type Snapshot = {
  at: number;
  overall: Level;
  metrics: Record<"cpu" | "ram" | "disk" | "cpuTemp" | "gpuTemp", Metric>;
  device: {
    cpuBrand: string | null; cpuCores: number | null; gpuName: string | null;
    ramUsedBytes: number | null; ramTotalBytes: number | null; uptimeSecs: number | null;
  };
  disks: { name: string; mount: string; totalBytes: number; freeBytes: number; freePct: number }[];
  cpuTempSource: "helper" | "lhm" | "counter" | "acpi" | "nvml" | null;
  intervalMs: number;
  cpu: { powerW: number | null; clockMhz: number | null; maxCorePct: number | null };
  gpu: {
    loadPct: number | null; vramUsedBytes: number | null; vramTotalBytes: number | null;
    vramPct: number | null; clockMhz: number | null; powerW: number | null; fanPct: number | null;
  };
  power: {
    cpuW: number | null; gpuW: number | null; batteryW: number | null;
    otherW: number | null; totalW: number | null;
    coverage: "full" | "components" | "partial" | "none";
  };
  fans: { name: string; rpm: number | null; pct: number | null }[];
  battery: {
    percent: number | null; charging: boolean; onAc: boolean;
    minutesLeft: number | null; dischargeW: number | null;
  } | null;
  fps: { process: string; fps: number; frameMsAvg: number; frameMsP99: number } | null;
  processes: { name: string; count: number; ramBytes: number; cpuPct: number }[];
  perf: {
    diskBusyPct: number | null; diskQueue: number | null; committedPct: number | null;
    pagesPerSec: number | null; cacheBytes: number | null; standbyBytes: number | null;
    modifiedBytes: number | null; freeBytes: number | null;
  } | null;
  helper: { running: boolean; driverOk: boolean; fpsEnabled: boolean; fpsError: string | null };
  session: { recording: boolean; elapsedSecs: number; game: string | null; auto: boolean };
};
```

Baterai kini **termasuk** (amandemen D19 → D38): dibaca best-effort lewat
`ROOT\WMI` tanpa admin, dan `battery: null` berarti perangkat tidak punya
baterai — bukan galat. Kunci `reasonKey` yang mungkin dikirim:

| Metrik | Aman | Waspada | Bahaya | Tidak tersedia |
|---|---|---|---|---|
| cpu | `cpu.ok` | `cpu.high` | `cpu.critical` | `cpu.unavailable` |
| ram | `ram.ok` | `ram.high` | `ram.critical` | `ram.unavailable` |
| disk | `disk.ok` | `disk.low` | `disk.critical` | `disk.unavailable` |
| cpuTemp | `temp.cpu.ok` | `temp.cpu.warm` | `temp.cpu.critical` | `temp.cpu.unavailable` |
| gpuTemp | `temp.gpu.ok` | `temp.gpu.warm` | `temp.gpu.critical` | `temp.gpu.unavailable` |
| baterai (kesehatan) | `battery.ok` | `battery.worn` | `battery.weak` | `battery.unknown` · `battery.none` |

Kunci lain (`storage.*`, `sess.*`, `perf.*`, `bn.*`) dipakai panel
non-ringkasan dan tetap mengikuti aturan yang sama: Rust mengirim kunci +
parameter, frontend merangkai kalimat ID/EN.

Disk mewakili partisi dengan ruang kosong **paling sedikit**; `disks` membawa
rincian per partisi untuk kartu detail.

### Ambang batas

| Metrik | Aman | Waspada | Bahaya | Dasar |
|---|---|---|---|---|
| Beban CPU | < 70% | 70–90% | > 90% | praktik umum monitoring |
| RAM | < 80% | 80–92% | > 92% | sebelum paging berat |
| Ruang disk | > 15% kosong | 8–15% | < 8% | Windows bermasalah < 10% |
| Suhu CPU | < 75 °C | 75–90 °C | > 90 °C | mendekati Tjmax CPU modern |
| Suhu GPU | < 80 °C | 80–90 °C | > 90 °C | batas aman GPU konsumen |
| Kesehatan baterai | ≥ 80% kapasitas desain | 60–80% | < 60% | ambang umum produsen laptop |
| Kesehatan drive | health "healthy", life ≥ 30% | life 10–30% atau suhu tinggi | Windows "unhealthy", prediksi gagal, life < 10% | SMART/Storage WMI (`hwinfo/storage.rs`) |

### Aturan

1. **Sustained, bukan sesaat.** Status berubah setelah kondisi bertahan 3 sampel (±6 detik). Mencegah ikon tray berkedip.
2. **Overall = level terburuk.** Metrik `unknown` tidak dihitung, tetapi tetap ditampilkan dengan tanda `?`.
3. **Alasan sebagai kunci i18n.** Rust mengirim `reasonKey` (`"ram.high"`, `"temp.cpu.critical"`); frontend menerjemahkan ke kalimat + saran tindakan.
4. **Tanpa angka palsu.** Sensor tidak tersedia → "Tidak terdeteksi di perangkat ini".

### Riwayat & penyimpanan

| Data | Lokasi | Retensi | Batasan yang ditulis di UI |
|---|---|---|---|
| Riwayat metrik untuk analisis | memori | 240 sampel (±8 menit @2 s) | hilang saat aplikasi ditutup; tidak ada histori jangka panjang (D33) |
| Konsumsi energi | `energy.json` | 400 hari | hanya waktu aplikasi berjalan; celah > 10 s dianggap sleep dan tidak diintegrasikan; perkiraan kecuali `coverage == "full"` (D34) |
| Sesi game | `sessions\<id>.json` | sampai dihapus pengguna | rekaman mulai manual atau otomatis saat FPS ≥ 20 selama 10 s; berhenti setelah 30 s tanpa FPS (D35) |
| Laporan cache | tidak disimpan | — | aplikasi hanya mengukur dan membuka folder; **tidak pernah menghapus** berkas pengguna (D36) |

---

## 8. UI/UX

### Sistem visual (adaptasi GitHub Primer, mode gelap)

- Kanvas `#0d1117`, permukaan `#161b22`, border rambut `#30363d`, teks `#e6edf3`, teks sekunder `#8b949e`.
- Aksen interaktif biru `#58a6ff`; tombol utama biru `#1f6feb` (hover `#1a5fd0` — lebih gelap, bukan lebih terang, agar teks putih tetap ≥ 4,5:1).
- Batas kontrol formulir (`<select>`) memakai `#6e7681` (4,12:1 di atas kanvas). Border rambut `#30363d` hanya 1,57:1, di bawah ambang 3:1 untuk komponen antarmuka (WCAG 2.2 SC 1.4.11).
- Hijau `#3fb950`, kuning `#d29922`, merah `#f85149` **hanya** untuk status kesehatan, tidak untuk tombol atau tautan.
- Tipografi system-ui; 14 px untuk isi, 16 px untuk judul panel; monospace untuk angka dan nilai teknis (`C:\`, sumber suhu).
- Radius 6 px, border 1 px, tanpa bayangan dekoratif; jarak kelipatan 4 px.
- Metrik disusun sebagai baris padat dalam satu kotak bergaris; baris terpilih ditandai garis biru 3 px di tepi kiri. Pil status memakai latar tipis + teks berwarna (kontras AA).
- Fokus keyboard selalu terlihat: cincin biru `#58a6ff` 2 px (outline untuk tombol/baris, ring untuk kontrol formulir). Pada baris metrik cincin digambar ke dalam (`outline-offset:-2px`) karena induknya `overflow:hidden`.
- Gerak 80 ms untuk hover/fokus, 200 ms untuk panel; tanpa animasi saat muat.

### Tray (permukaan utama)

- Ikon: hijau / kuning / merah / abu-abu (`?` jika semua sensor gagal). Warna **selalu** disertai teks.
- Tooltip 3 baris: status + alasan, suhu CPU, RAM%.
- Klik kiri → jendela muncul menempel di pojok kanan bawah (perhitungan manual, D22). Klik kanan → Buka / Overlay / Pengaturan / Keluar.

### Jendela detail

Ukuran 460×700 (minimum 400×560), dekorasi jendela standar. Tata letak
responsif: header, tab, konten, dan footer memakai satu kolom terpusat dengan
lebar maksimum 896 px dan padding 16 px, sehingga saat jendela dimaksimalkan
konten tetap berada di tengah dengan panjang baris yang nyaman dibaca, bukan
melebar mengikuti layar. Tujuh tab:

| Tab | Isi |
|---|---|
| Ringkasan | banner status, lima baris metrik, panel "Kenapa?", footer sumber suhu |
| Spesifikasi | CPU/GPU/RAM/board/BIOS/disk/jaringan dari WMI, dengan `errors` bila ada yang gagal |
| Penyimpanan | kesehatan drive (SMART), ruang per volume, kesehatan baterai, laporan cache (hanya ukur + buka folder) |
| Analisis | skor kinerja, bottleneck, temuan berparameter dari 240 sampel terakhir |
| Daya | daya CPU/GPU/baterai, total + cakupan, kWh hari/minggu/bulan, biaya, grafik harian |
| Game | status FPS, rekam sesi, daftar replay + ringkasan, pengaturan overlay |
| Jaringan | tes kecepatan manual (latensi/jitter/unduh/unggah) + penjelasan batasannya |

Komponen bersama tetap: banner status di atas, `role="status"`, dan footer waktu
update. Tab memakai pola WAI-ARIA `tablist` (panah kiri/kanan, Home/End).

### Overlay game (opt-in, D37)

- Jendela transparan, selalu di atas, **tembus klik**, tanpa fokus.
- Hanya menampilkan pilihan pengguna: FPS, suhu CPU, suhu GPU, beban.
- Ditempel di salah satu sudut monitor utama; ukuran mengikuti jumlah baris.
- Hanya muncul di game **borderless/windowed**; game fullscreen eksklusif tidak
  bisa ditimpa tanpa hook grafis — batasan ini ditulis di UI, bukan disembunyikan.
- Dinyalakan dari tab Game atau menu tray; default mati.

### Alur & state

- Tutup jendela = sembunyi ke tray; keluar hanya lewat menu.
- First run: satu layar penjelasan singkat (bukan wizard).
- Pengaturan: bahasa (ID/EN), interval (1/2/5 s), sumber suhu (Otomatis/ACPI/LHM/Nonaktif), mulai terminimalkan, helper driver (opt-in, UAC), overlay (aktif/sudut/isi), tarif listrik + mata uang + perkiraan watt komponen lain, rekam sesi otomatis.
- Empty state dirancang: baris "Tidak terdeteksi" + penjelasan; tab yang tidak
  punya data menampilkan sebabnya (mis. "butuh helper", "kartu non-NVIDIA").

### Aksesibilitas

Kontras AA · fokus keyboard terlihat · status tidak hanya warna · teks ≥ 14 px · animasi minimal.

Detail yang dipegang implementasi (lihat `docs/a11y.md` untuk bukti ukur):

- Landmark `main`; heading `h1` per tampilan + heading tak terlihat untuk grup metrik.
- Baris metrik memakai `aria-current` (bukan `aria-pressed`, karena pilihan tidak bisa dibatalkan) dan `aria-controls` ke panel "Kenapa?"; detail angka ikut masuk nama aksesibel.
- `role="status"` pada banner (tanpa `aria-live` ganda); galat simpan memakai `role="alert"` yang dipasang ulang tiap kegagalan.
- Catatan di bawah kontrol formulir ditautkan lewat `aria-describedby`; opsi bahasa membawa `lang` masing-masing.
- Fokus tidak hilang saat kartu perkenalan ditutup atau saat jendela dimunculkan dari tray.

---

## 9. Error handling & edge cases

| Skenario | Perilaku |
|---|---|
| WMI lambat/error/timeout | Anggaran 300 ms per provider; hasil yang lebih lambat tetap dipakai bila ada, tetapi dicatat sebagai kegagalan (D21). Error → metrik "tidak tersedia" |
| Provider gagal 5x berturut | Circuit breaker: nonaktif 5 menit, lalu coba lagi |
| LHM tidak berjalan | `LhmWmiProvider` gagal senyap → fallback counter/ACPI/NVML |
| Helper tidak dibangun / hilang | Tab tetap berfungsi; status helper menyebut `ArxseusHelper.exe` tidak ditemukan, suhu core/FPS ditandai tidak tersedia |
| UAC helper dibatalkan | Helper tidak berjalan, settings tetap mati atau dikembalikan; tidak ada percobaan elevasi berulang |
| Tes kecepatan tanpa `curl.exe` / offline | `error: "no_curl"` / `"offline"`, bukan angka 0 Mbps; tidak ada retry otomatis |
| Overlay pada game fullscreen eksklusif | Overlay tidak terlihat; UI menjelaskan batasan borderless/windowed |
| Berkas energi/sesi rusak | Diabaikan atau dilewati; aplikasi tetap jalan dan menulis berkas baru (D34/D35) |
| Folder sesi tidak bisa ditulis | Sesi berhenti dengan galat yang terlihat; rekaman di memori tidak menjatuhkan poller |
| Butuh admin untuk sensor tertentu | Aplikasi utama tidak pernah minta elevasi; fitur ditandai tidak tersedia sampai helper dinyalakan pengguna |
| Sleep/resume | Gap > 10 s → reset penghitung sustained, ambil sampel baru |
| Dua instance | Instance kedua memunculkan jendela yang ada, lalu keluar |
| Tray di monitor kedua / DPI beda | Posisi jendela dihitung ulang saat diklik |
| Berjalan berhari-hari | Tanpa histori → tidak ada pertumbuhan memori |
| Aplikasi jadi beban | sysinfo 2 s, suhu 5 s, di luar thread UI |

---

## 10. Strategi pengujian

1. **Black-box** — tabel skenario: buka/tutup, tray, ganti bahasa, setting tersimpan, sensor hilang.
2. **Akurasi** — 5 sampel per metrik vs Task Manager & HWiNFO, catat selisih % (target < 5%).
3. **Uji pemahaman (klaim inti)** — 2 kondisi: angka mentah vs aplikasi; ukur ketepatan + waktu.
4. **SUS** — 13 responden, 10 pertanyaan standar.
5. **Fault injection** — flag `--simulate-missing-temp` untuk demo "sensor hilang" saat sidang.
6. **Soak test** — 30 menit; catat CPU & RAM aplikasi sendiri.
7. **Pilot** — 2 orang sebelum uji penuh, untuk menangkap masalah pemahaman lebih awal.
8. **Fitur tambahan (Des 2026)** — tabel black-box baru: helper opt-in + UAC, overlay tembus klik, tes kecepatan saat offline/tanpa curl, baterai di laptop, rekam/replay sesi, energi bertahan setelah restart, spesifikasi/penyimpanan/cache, dan perilaku saat helper mati.
9. **Paritas i18n** — `src-tauri/tests/i18n_parity.rs` memeriksa 409 kunci ID = EN, parameter `{...}` sama, dan setiap pemanggilan literal `t("...")` punya entri. Dijalankan oleh `cargo test`.
10. **NFR ulang** — startup, working set, CPU idle, ukuran installer, dan jumlah koneksi diukur lagi pada build final; angka lama tidak boleh dipakai untuk build yang berbeda.

Instrumen siap pakai (skenario tugas, stimulus, formulir SUS/akurasi, etika,
rekap) ada di `docs/responden.md`. Alat stimulus: `docs/ramfill.ps1`
(memicu Waspada/Bahaya lewat RAM), `docs/kartu-angka.html` (pembanding angka
mentah dengan nilai yang sama), `docs/load.ps1` (beban CPU, tidak dipakai di
mesin uji karena dibatasi ±60–70%).

---

## 11. Risiko & mitigasi

| Risiko | Dampak | Mitigasi |
|---|---|---|
| Suhu core tidak terbaca di laptop demo | Konsep melemah | LHM opsional + `--simulate-missing-temp` + narasi jujur |
| WMI hang / butuh admin | App freeze | Timeout + circuit breaker + tanpa elevasi |
| Toolchain belum siap (Rust, MSVC, WebView2) | Makan 1 hari | Pre-flight di Hari 1 |
| 13 responden dalam 3 minggu | Data SUS kurang | Pilot minggu ke-2, uji penuh minggu ke-3 |
| SUS < 68 | Target meleset | Perbaikan hasil pilot sebelum uji penuh |
| Waktu habis | Fitur setengah | Urutan prioritas: sensor → status → tray → UI → bilingual → pengujian |
| Helper .NET diblokir antivirus/Memory Integrity | Suhu core/FPS tidak tersedia | Helper opt-in, batasan ditulis di UI; aplikasi tetap penuh tanpa helper |
| Tes kecepatan memakai kuota | Pengguna terkejut | Hanya manual, volume (±35 MB) disebut di UI sebelum tombol ditekan |
| Perf WMI menambah beban idle | NFR CPU < 2% gagal | Thread terpisah tiap 4 detik; ukur ulang saat soak, matikan bila melewati target |
| Overlay tidak terlihat di fullscreen eksklusif | Fitur tampak rusak | Batasan dijelaskan di tab Game; uji dengan borderless |
| Data JSON rusak saat listrik mati | Kehilangan riwayat sejak simpan terakhir (≤ 60 s) | Saat baca, JSON rusak dianggap kosong dan aplikasi tidak panic; tidak ada pemulihan otomatis |

---

## 12. Decision Log

| # | Keputusan | Alternatif ditolak | Alasan |
|---|---|---|---|
| D1 | Dinilai sebagai gelar karya | Produk pasar | Jawaban user |
| D2 | Tauri v2 + Rust + React/TS/Vite/Tailwind, Windows-only | Electron, .NET | Ringan, permintaan user |
| D3 | 8 mahasiswa non-IT + 5 keluarga non-teknis | Satu kelompok | Klaim "awam" defensible |
| D4 | Mode 3 minggu (deadline 4 Des) | — | Jawaban user |
| D5 | Prototype/Iterative + SUS + black-box + akurasi + pemahaman | Waterfall, RAD | Paling cocok untuk IMK |
| D6 | 4 Des = aplikasi; laporan menyusul | Deadline laporan | Jawaban user |
| D7 | Bilingual ID + EN via dictionary | ID saja | Permintaan user |
| D8 | EN tersedia, pengujian dalam ID | Uji dua bahasa | Data bersih |
| D9 | Rust poller + event push | Frontend polling, sidecar | Tray andal, satu sumber logika |
| D10 | Hibrida: sensor sendiri + LHM opsional | Sidecar penuh, driver sendiri | Akurasi tanpa melanggar NFR |
| D11 | Satu `Snapshot`, 3 level + `unknown` | 5 level, angka mentah | Beban kognitif awam |
| D12 | Status berubah setelah 3 sampel bertahan | Realtime | Mencegah ikon berkedip |
| D13 | Tray utama + jendela detail | Dashboard-only | Nilai < 3 detik |
| D14 | Warna selalu + teks | Warna saja | Aksesibilitas |
| D15 | Timeout 300 ms + circuit breaker per provider | Satu sensor gagal = app gagal | Reliabilitas |
| D16 | sysinfo 2 s, suhu 5 s | Semua 1 s | WMI mahal |
| D17 | Ambang batas di §7 | Angka karangan | Dapat dipertahankan di sidang |
| D18 | Suhu CPU best-effort + LHM dipasang di mesin demo | Paksa driver sendiri, ACPI dengan admin | Hasil probe: ACPI `0x80041003`, LHM opsional terbukti jalurnya |
| D19 | Baterai dikeluarkan dari MVP | Menambah dependensi baterai | Mesin uji desktop tanpa baterai; metrik tak teruji = risiko tak perlu. **Diamandemen D38**: baterai dikembalikan best-effort lewat WMI |
| D20 | Settings JSON polos di `%APPDATA%` | `tauri-plugin-store` | Satu dependensi lebih sedikit; format cukup 4 field |
| D21 | Anggaran waktu 300 ms bersifat "lembut" | Bunuh thread provider | Koneksi WMI tidak `Send`; membunuh thread akan membocorkan COM. Thread poller di luar UI, jadi UI tetap responsif |
| D22 | Jendela detail ditempatkan manual di pojok kanan bawah | `tauri-plugin-positioner` | Perilaku yang sama (menempel ke tepi tray) tanpa satu dependensi tambahan; margin 12 px dari kanan dan 56 px dari bawah dikalikan `scale_factor` |
| D23 | Label menu & tooltip tray dikirim dari React | Teks tray ditulis di Rust | Menjaga satu sumber terjemahan; Rust hanya mengirim `level` dan `reasonKey` |
| D24 | Single instance memakai `tauri-plugin-single-instance` | Mutex Win32 buatan sendiri | Plugin resmi Tauri v2: mutex bernama + saluran IPC sudah diuji, cukup 3 baris; instance kedua memunculkan jendela yang ada lalu keluar (exit 0). Mutex manual berarti menulis ulang IPC dan menangani kasus balapan start |
| D25 | `--simulate-missing-temp` mematikan semua provider suhu (LHM, ACPI, NVML) saat runtime, tanpa menulis berkas settings; flag yang dibawa instance kedua juga mengaktifkan mode ini pada instance yang sudah berjalan | Mengubah setelan `temperatureSource` ke `off` | Setelan pengguna tidak boleh berubah karena flag demo. Karena NVML dimatikan seluruhnya, nama GPU juga tidak tampil — itu konsekuensi yang diterima dan dicatat di `docs/black-box.md` |
| D26 | Nama produk **ArxseusMonitor**: `productName` = `ArxseusMonitor`, `identifier` = `com.arxseus.monitor`, folder settings `%APPDATA%\ArxseusMonitor`, binary `arxseus-monitor.exe` | Tetap `hwmonitor` / `com.hwmonitor.app` | Nama final ditetapkan pemilik proyek (16 Nov) sebelum repo `Kizter/ArxseusMonitor` dipublikasikan. Settings lama di `%APPDATA%\hwmonitor` tidak dimigrasikan karena belum ada pengguna; berkas bukti historis di `docs/` tetap memakai nama lama dan tidak diubah |
| D27 | Uji responden (SUS + uji pemahaman 13 orang) **tidak dijalankan**; evaluasi memakai black-box, soak test, audit aksesibilitas, dan akurasi vs Task Manager | Menjalankan 8 mahasiswa + 5 keluarga | Keputusan pemilik proyek (16 Nov). Konsekuensi dicatat jujur: kriteria §5 nomor 3 dan 4 tidak punya data. Instrumen tetap disimpan di `docs/responden.md` sebagai rancangan metode, bukan sebagai bukti |
| D28 | Akurasi dibuktikan terhadap counter Windows `% Processor Time` / `Available MBytes` / `Get-Volume`, bukan GUI Task Manager; basis CPU = `% Processor Time` (sama dengan `sysinfo`) | Membandingkan dengan angka CPU Task Manager apa adanya | GUI tidak bisa diotomasi, dan Task Manager Win11 memakai `% Processor Utility` (berbobot turbo). Pada beban yang sama Utility 82,8% vs Time/aplikasi ~52%; membandingkan keduanya akan terlihat seperti galat padahal beda definisi metrik. Bukti: `docs/akurasi.md` |
| D29 | NFR "jaringan: 0 request" ditulis dua bagian: backend Rust + frontend 0 request, runtime WebView2 2 koneksi TLS ke Microsoft saat start. `additionalBrowserArgs` tidak dipakai | Menulis "0 request" apa adanya; memaksa flag Chromium | Pengukuran (`docs/jaringan.md`) menunjukkan 8 flag `--disable-*` terpasang tetapi jumlah koneksi tetap 2, dan `--host-resolver-rules` dibuang WebView2. Klaim harus sesuai yang terukur; demo offline dilakukan dengan adaptor jaringan dimatikan |
| D30 | **Helper C#/.NET opt-in** untuk suhu core, kipas, daya CPU, dan FPS. Aplikasi utama tetap tanpa elevasi; helper hanya dijalankan setelah pengguna menyalakan "Driver LibreHardwareMonitor" di Pengaturan, dan UAC muncul saat peluncuran helper (serta setiap aplikasi dibuka selama setelan itu aktif). Default mati | Menambah driver sendiri; memaksa admin saat start; membundel LHM GUI | Tanpa driver, suhu core dan FPS tidak terbaca di Windows. Memisahkan helper membuat aplikasi utama tetap bisa berjalan tanpa hak istimewa, dan penolakan UAC tidak membuat aplikasi gagal. Kode: `sensors/helper.rs`, `helper/ArxseusHelper/`, manifest `requireAdministrator` |
| D31 | **Zona termal PDH** (`\Thermal Zone Information\Temperature`) dipakai sebagai perkiraan suhu saat WMI ACPI gagal | Menampilkan "tidak tersedia" saja; memaksa admin untuk ACPI WMI | Counter terbaca tanpa admin di mesin uji, sedangkan `MSAcpi_ThermalZoneTemperature` gagal `0x80041003`. Nilainya suhu zona, bukan core, jadi UI memberi label "perkiraan" dan tidak dipakai untuk klaim akurasi suhu core |
| D32 | **Tes kecepatan manual** lewat `curl.exe` ke `speed.cloudflare.com` (±25 MB unduh + ±10 MB unggah), hanya saat tombol ditekan | HTTP client baru di Rust; `fetch` dari WebView | Menambah TLS stack ke backend berarti dependensi dan permukaan serangan baru. `curl.exe` sudah ada di Windows 10/11. Tidak ada request otomatis, dan volume data disebut di UI sebelum tes |
| D33 | **Analisis berbasis aturan offline**, riwayat 240 sampel di memori, temuan berupa kunci i18n + parameter. Data tidak terbaca tidak pernah dianggap nol | Model bahasa lokal/cloud; menyimpan histori ke disk | Offline penuh, dapat dijelaskan di sidang, dan tidak menambah dependensi. Riwayat pendek cukup untuk "kenapa lambat sekarang" tanpa menjadi database |
| D34 | **Energi disimpan sebagai JSON polos** (`energy.json`), dipangkas ke 400 hari, disimpan tiap 60 detik. Integrasi daya berhenti pada celah > 10 detik | Database time-series; menyimpan tiap sampel | Satu berkas kecil, mudah diperiksa, tanpa mesin database. Batasan "hanya saat aplikasi berjalan" dan `coverage` ditulis di UI |
| D35 | **Sesi game disimpan satu berkas JSON per sesi** di `%APPDATA%\ArxseusMonitor\sessions\`, dimulai manual atau otomatis saat FPS ≥ 20 selama 10 detik, berhenti setelah 30 detik tanpa FPS. Pengguna bisa menghapus | Merekam terus-menerus; database | Rekaman hanya saat sesi aktif, mudah dihapus, dan tidak menambah dependensi. Tanpa helper, sesi tetap bisa direkam tetapi tanpa FPS |
| D36 | **Pembersih cache tidak dijalankan.** Aplikasi hanya mengukur ukuran folder cache dan menawarkan "buka folder"; penghapusan dilakukan pengguna di Explorer | Tombol "bersihkan sekarang" | Menghapus berkas pengguna bukan tugas monitor dan berisiko merusak aplikasi lain. Laporan tetap informatif tanpa hak istimewa |
| D37 | **Overlay game opt-in**, jendela transparan selalu di atas dan tembus klik, hanya FPS/suhu/beban, tanpa hook grafis. Hanya untuk game borderless/windowed | Overlay via hook DirectX/anti-cheat bypass | Hook grafis menambah risiko keamanan, konflik anti-cheat, dan driver. Batasan fullscreen eksklusif ditulis jujur di UI |
| D38 | **Baterai dikembalikan** sebagai fitur best-effort lewat `ROOT\WMI` (`BatteryStaticData`, `BatteryFullChargedCapacity`, `BatteryCycleCount`), tanpa admin. Desktop → `battery: null`; kapasitas tidak masuk akal → `unknown`. Ambang 80%/60% | Tetap mengeluarkan baterai (D19) | Data tersedia tanpa dependensi baru di laptop; mesin uji desktop tidak punya baterai, jadi jalur ini **belum terverifikasi di perangkat keras** dan dicatat sebagai batasan |
| D39 | **Fitur kontribusi Desember 2026 di-approve dan dipertahankan**, bukan di-revert. DESIGN.md §3/§4/§5/§7/§8 diamandemen lewat D30–D38, cacat diperbaiki, dan bukti pengujian ditambah | Revert seluruh PR #1 (arsip `audit/dec-2026-revert`) | Keputusan pemilik proyek: pekerjaan fitur punya nilai, dan melanggar roadmap bukan alasan membuangnya. Yang wajib adalah batasannya disahkan, klaim tidak berlebihan, dan kualitas dijaga |
| D40 | **Tab "Tanya PC" dihapus** dari frontend dan backend (command `ask_pc`, `Answer`, `detect_intent`, `answer`, `game_ready`, kunci `ask.*`/`ready.*`), bukan disembunyikan. Analisis tetap tersedia di tab Analisis (bottleneck + temuan berparameter) dan tab Game (kesiapan FPS/overlay) | Mempertahankan chatbot aturan sebagai tab terpisah | Fitur ini over-engineering: pertanyaan yang didukung hanyalah pintasan ke angka yang sudah tampil di tab lain, dan jawabannya menduplikasi `bottleneck`/`analyze` dengan kosakata pemahaman baru. Menghapusnya mengurangi permukaan uji dan kunci terjemahan tanpa kehilangan data. Keputusan pemilik proyek (4 Des 2026) |
| D41 | **Ikon produk memakai lambang dari logo merek yang diunggah** (5 Des 2026). Ikon aplikasi/installer = lambang pada ubin putih membulat; ikon tray = ubin membulat berwarna level dengan lambang putih di tengah, sehingga warna tetap menjadi sinyal status; README memakai wordmark dengan varian tema terang/gelap | Tetap memakai ikon bawaan Tauri, atau ikon tray lingkaran polos | Identitas produk harus terlihat di taskbar, notification area, dan halaman repo. Bentuk lambang menyimpan identitas; warna ubin mempertahankan makna status yang sudah diuji. Topeng alpha tray disimpan mentah (32×32) agar tidak menambah decoder gambar |

---

## 13. Pertanyaan terbuka

1. **Jalur helper/LHM** — helper .NET Framework 4.7.2 sudah dibangun dan pada 4 Des 2026 berjalan elevated: driver aktif (`driverOk: true`), CPU 76 °C / 48,8 W / 3774 MHz, kipas 2575 RPM, FPS ETW aktif. Pada 5 Des 2026 Windows Defender **memblokir driver WinRing0** (`R0ArxseusHelper.sys`, service error 7000 "file contains a virus or potentially unwanted software"), sehingga `driverOk=false` dan suhu core tidak terbaca; FPS ETW tetap berjalan karena tidak butuh driver. Untuk demo, driver tidak ditandatangani perlu pengecualian Defender atau build bertanda tangan. Ini batasan lingkungan/signing, bukan kegagalan aplikasi.
2. **Jalur baterai belum terverifikasi di perangkat keras.** Mesin uji desktop tidak punya baterai; yang bisa dibuktikan di sini hanya `battery: null` (bukan panic). Perlu satu laptop untuk memeriksa `healthPct`, `cycleCount`, dan daya pengosongan.
3. **Tes kecepatan** sudah diukur pada build kandidat 5 Des 2026 dengan jaringan aktif: 65,5 Mbps unduh / 15,2 Mbps unggah, latensi 40 ms, jitter 17 ms (`speed.cloudflare.com`). Percobaan offline (`no_curl`/`offline`) belum diulang pada build final.
4. Identitas visual: ikon aplikasi/installer dan ikon tray sudah memakai lambang merek (D41). Ikon aplikasi berupa ubin putih membulat dengan lambang dari logo; ikon tray berupa ubin berwarna level dengan lambang putih. Belum diuji pada taskbar/notification area berskala 100 % (mesin uji 150 %).
5. Publikasi: repo `Kizter/ArxseusMonitor` berisi kode + dokumen bukti; lisensi belum ditentukan.
6. Angka CPU Task Manager perlu dibaca manual sekali saat demo untuk mengonfirmasi bahwa selisihnya memang karena `% Processor Utility` (bukan `% Processor Time`) — `docs/akurasi.md`.
7. Koneksi TLS bawaan runtime WebView2 (2 buah ke Microsoft) belum bisa dimatikan dari konfigurasi aplikasi; bila klaim "tanpa jaringan" dituntut mutlak, demo dilakukan dengan adaptor jaringan dimatikan (`docs/jaringan.md`).
8. Overlay game sudah diuji fungsional (tembus klik, topmost, borderless). Uji ulang 5 Des 2026 menemukan **deadlock**: mengaktifkan overlay pertama kali saat aplikasi berjalan membekukan aplikasi karena command sinkron berjalan di thread utama sementara WebView2 menunggu thread itu. Diperbaiki dengan menjadikan `save_settings` async dan menjadwalkan toggle overlay dari menu tray di thread lain; setelah perbaikan, `save_settings` selesai dalam 82 ms dan jendela overlay muncul. Tetap belum diuji pada beragam game/anti-cheat; batasan fullscreen eksklusif berlaku.
9. NFR §4 (CPU idle, working set, startup, ukuran installer) sudah diukur ulang pada build final 5 Des 2026: startup 327–526 ms, binary 5,20 MiB, MSI 5,52 MiB, NSIS 3,83 MiB, CPU idle median 0,04% mesin, working set 35,2–56,5 MB (`docs/soak-test.md` Seri 4, `docs/pembaruan-des-2026.md`).

