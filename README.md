<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/logo-dark.png">
    <img src="docs/img/logo-light.png" width="360" alt="ArxseusMonitor">
  </picture>
</p>

# ArxseusMonitor

Monitor kesehatan hardware untuk pengguna awam (Windows 10/11). Aplikasi membaca
metrik hardware, menerjemahkannya menjadi tiga status yang bisa langsung
dipahami — **Aman**, **Waspada**, **Bahaya** — plus status **Menunggu data** bila
sebuah sensor tidak terbaca, lalu menampilkan saran tindakan singkat.

Tiga permukaan:

- **Ikon system tray** — jawaban cepat: warna status, tooltip berisi status satu
  baris dan angka utama.
- **Jendela detail** — tujuh tab: ringkasan, spesifikasi, penyimpanan,
  analisis, daya, game, dan jaringan. Panel "Kenapa?" menjelaskan
  alasan status dengan bahasa sehari-hari. Saat jendela diperbesar atau
  dimaksimalkan, konten tetap terpusat pada lebar baca yang nyaman.
- **Overlay game** (opsional) — FPS/suhu/beban di atas game borderless, tembus
  klik, hanya muncul bila dinyalakan.

![Jendela aplikasi](docs/img/aplikasi.png)

## Fitur

| Tab | Isi |
|---|---|
| Ringkasan | lima metrik kesehatan (CPU, RAM, ruang disk, suhu CPU, suhu GPU), panel "Kenapa?", saran tindakan |
| Spesifikasi | CPU/GPU/RAM/board/BIOS/disk/jaringan dari WMI, dengan catatan bila ada bagian gagal dibaca |
| Penyimpanan | kesehatan drive (SMART), ruang per volume, kesehatan baterai, ukuran cache (hanya dilaporkan; tidak ada penghapusan) |
| Analisis | skor kinerja, bottleneck, temuan berparameter dari 240 sampel terakhir — berbasis aturan, offline |
| Daya | daya CPU/GPU/baterai, total + cakupan, kWh hari/minggu/bulan, biaya listrik, grafik harian |
| Game | status FPS, rekam sesi, daftar replay + ringkasan, pengaturan overlay |
| Jaringan | tes kecepatan manual (latensi, jitter, unduh, unggah) dengan batasan yang ditulis jelas |

Teks tersedia dalam **Indonesia dan Inggris**; Rust mengirim kunci, frontend
menerjemahkan.

## Prinsip

- **Aplikasi utama tanpa admin, tanpa telemetri, tanpa database.** Pemantauan
  tidak membuka koneksi apa pun. Runtime WebView2 bawaan Microsoft tetap membuka
  dua koneksi TLS saat start — terukur di `docs/jaringan.md`.
- **Fitur yang butuh hak istimewa bersifat opt-in.** Helper C#/.NET (suhu core,
  kipas, daya CPU, FPS) hanya berjalan setelah pengguna menyalakannya di
  Pengaturan; UAC muncul saat dinyalakan dan setiap aplikasi dibuka selama
  setelan itu aktif. Default mati (D30).
- **Tes kecepatan hanya saat diminta.** Tidak ada request otomatis; tombol tes
  memakai `curl.exe` ke `speed.cloudflare.com` (±35 MB) (D32).
- **Tidak ada angka palsu.** Sensor yang gagal ditandai "tidak tersedia", bukan
  diisi 0 °C, dan aplikasi tidak panic.
- **Status tidak berkedip.** Status baru berubah setelah 3 sampel bertahan
  (±6 detik pada interval 2 detik).
- **Warna tidak pernah sendirian.** Setiap status selalu disertai teks dan ikon.

## Stack

| Lapisan | Teknologi |
|---|---|
| Shell desktop | Tauri v2 |
| Backend | Rust (edition 2024) |
| Frontend | React 19 + TypeScript + Vite 8 |
| Styling | Tailwind CSS v4 (plugin Vite, CSS-first) |
| Helper opsional | C#/.NET Framework 4.7.2 + LibreHardwareMonitorLib + ETW |

Sumber kebenaran ada di Rust: polling dan perhitungan status dilakukan di thread
sendiri, frontend hanya merender snapshot terakhir. Alasannya, WebView2
men-throttle timer JavaScript saat jendela tersembunyi di tray.

## Menjalankan

```bash
npm install
npm run tauri dev            # jalankan aplikasi (hot reload)

npm run build:helper         # opsional: bangun helper .NET (butuh .NET SDK)
npm run tauri build          # build installer Windows (MSI + NSIS)
npm run build                # typecheck + vite build
npm run lint                 # typecheck + cargo clippy -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Tanpa helper, aplikasi tetap berjalan penuh; hanya suhu core CPU, kipas, daya
CPU, dan FPS yang tidak tersedia.

Mode demo untuk kondisi "sensor suhu tidak tersedia":

```bash
cargo run --manifest-path src-tauri/Cargo.toml -- --simulate-missing-temp
```

Flag yang sama juga berlaku pada instance yang sudah berjalan: menjalankan exe
dengan flag itu akan memaksa mode simulasi pada instance di tray dan memunculkan
jendelanya.

Alat bantu di `docs/`:

```bash
cargo run --example probe --manifest-path src-tauri/Cargo.toml     # uji provider sensor
cargo run --example snapshot --manifest-path src-tauri/Cargo.toml  # snapshot JSON
powershell -NoProfile -ExecutionPolicy Bypass -File docs\soak.ps1 -Minutes 30
powershell -NoProfile -ExecutionPolicy Bypass -File docs\akurasi.ps1 -LoadThreads 8
```

## Ambang batas status

| Metrik | Aman | Waspada | Bahaya |
|---|---|---|---|
| Beban CPU | < 70% | 70–90% | > 90% |
| Pemakaian RAM | < 80% | 80–92% | > 92% |
| Ruang disk kosong (C:) | > 15% | 8–15% | < 8% |
| Suhu CPU | < 75 °C | 75–90 °C | > 90 °C |
| Suhu GPU | < 80 °C | 80–90 °C | > 90 °C |
| Kesehatan baterai | ≥ 80% | 60–80% | < 60% |

Status keseluruhan = level terburuk dari metrik yang terbaca. Metrik yang tidak
terbaca tidak dianggap aman maupun berbahaya. Ambang lengkap dan dasar teknisnya
ada di `DESIGN.md` §7.

## Hasil pengujian

| Berkas | Isi |
|---|---|
| `docs/black-box.md` | 12 skenario fungsional pada build debug dan release |
| `docs/soak-test.md` | Tiga sesi (52 menit + 30 menit final): CPU idle 0,02–0,04% mesin, working set 34–56 MB, tanpa kebocoran handle |
| `docs/a11y.md` | Audit aksesibilitas: kontras AA, fokus keyboard, nama aksesibel, landmark |
| `docs/sensor-probe.md` | Hasil probe tiap provider sensor di mesin uji |
| `docs/akurasi.md` | Akurasi CPU/RAM/disk vs counter Windows: median selisih 0,3% / 0,2% / 0,1% |
| `docs/jaringan.md` | Pemakaian jaringan terukur: aplikasi 0 koneksi, runtime WebView2 2 koneksi TLS |
| `docs/pembaruan-des-2026.md` | Catatan verifikasi fitur Desember 2026: yang sudah diukur dan yang belum |
| `docs/responden.md` | Rancangan instrumen uji responden (tidak dijalankan, lihat D27 di `DESIGN.md`) |

Angka build rilis Fase 4 (lima kartu): binary 4,55 MB, MSI 2,18 MiB, NSIS
1,49 MiB, startup 268–336 ms sampai jendela tampil, CPU idle 0,02%
(target < 2%), working set 34–53 MB (target < 150 MB).

Build rilis Desember 2026 (tujuh tab + helper): binary 5,20 MiB, MSI 5,52 MiB,
NSIS 3,83 MiB, startup 327–526 ms (tiga kali, cache hangat), dan pengukuran
beban akhir ada di `docs/soak-test.md`. Detail verifikasi fitur di
`docs/pembaruan-des-2026.md`.

## Batasan yang diketahui

- **Windows saja.** Ditulis untuk Win32 (tray, WMI, NVML) — tidak ada target
  macOS/Linux.
- **Suhu CPU tidak selalu tersedia.** Tanpa helper/driver, Windows menolak
  membaca `MSAcpi_ThermalZoneTemperature` (`0x80041003`). Aplikasi mencoba
  counter zona termal sebagai perkiraan, lalu menandainya "Menunggu data" bila
  keduanya gagal — bukan menebak.
- **Helper membutuhkan UAC** (saat dinyalakan dan setiap aplikasi dibuka selama
  setelan aktif) dan bisa diblokir Memory Integrity atau antivirus. Helper sudah
  berhasil dikompilasi; jalur driver + FPS pernah berjalan (4 Des 2026), tetapi
  pada 5 Des Windows Defender memblokir driver WinRing0 yang tidak ditandatangani
  (`service error 7000`). FPS ETW tetap berjalan karena tidak memakai driver.
  Untuk demo, tambahkan pengecualian Defender atau gunakan driver bertanda tangan.
- Suhu GPU bergantung pada NVML; kartu non-NVIDIA tidak terbaca.
- **Baterai best-effort.** Dibaca lewat `ROOT\WMI` tanpa admin; mesin desktop
  tidak punya baterai sehingga jalur ini belum diuji di laptop.
- **Overlay hanya untuk game borderless/windowed.** Game fullscreen eksklusif
  tidak bisa ditimpa tanpa hook grafis, dan hook sengaja tidak dipakai.
- **Tes kecepatan butuh `curl.exe` dan jaringan.** Bila keduanya tidak ada,
  aplikasi melaporkan `no_curl`/`offline`, bukan angka 0 Mbps.
- **Angka CPU memakai basis `% Processor Time`**, sama dengan `sysinfo`. Task
  Manager Windows 11 menampilkan `% Processor Utility` yang memberi bobot turbo,
  jadi saat CPU di-turbo angka di aplikasi ini tampak lebih rendah. Terhadap basis
  yang sama selisihnya 0,3% (`docs/akurasi.md`).
- **Runtime WebView2 membuka dua koneksi TLS ke Microsoft** saat start (di luar
  kendali konfigurasi Tauri, diukur di `docs/jaringan.md`).
- Riwayat metrik hanya 240 sampel di memori (±8 menit); energi disimpan 400 hari
  dan sesi game per berkas, bukan database.
- Uji pemahaman ke pengguna awam belum dijalankan, sehingga klaim "lebih mudah
  dipahami daripada angka mentah" belum punya data responden (D27).

## Dokumen

- `DESIGN.md` — desain lengkap: tujuan, batasan, arsitektur, ambang batas,
  rencana pengujian, dan seluruh keputusan (D1–D40).
- `AGENTS.md` — konvensi kerja dan riwayat fase pengembangan.
