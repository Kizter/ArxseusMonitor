# Pembaruan Desember 2026 — fitur tambahan

Status: **terkompilasi, teruji fungsional, dan dibangun sebagai rilis.**
Dokumen ini mencatat hasil verifikasi build kandidat 5 Des 2026 setelah PR #1
di-approve (D39) dan revisi 4 Des (D40). Semua angka adalah pengukuran pada
mesin uji, bukan perkiraan.

## Ringkasan yang berubah

| Area | Perubahan |
|---|---|
| Tab | Tujuh tab: Ringkasan, Spesifikasi, Disk & Baterai, Analisis, Daya, Game, Jaringan. Tab "Tanya PC" dihapus dari frontend dan backend (D40) |
| Tata letak | Shell responsif `max-w-4xl` (896 px) terpusat; header, tablist, panel, footer sejajar. Pengaturan `max-w-2xl` (672 px) |
| Overlay | Jendela transparan, topmost, tembus klik; dibuat saat startup maupun saat aplikasi sudah berjalan |
| Helper | .NET 4.7.2 + LibreHardwareMonitor + ETW; driver diblokir Defender pada 5 Des, FPS ETW tetap jalan |
| Data | Energi (`energy.json`), sesi game per berkas, tes kecepatan manual — semua JSON polos tanpa database |

## Gate build final

Perintah dijalankan dari akar repo pada 5 Des 2026:

| Pemeriksaan | Hasil |
|---|---|
| `npm run typecheck` | bersih |
| `cargo fmt --check` | bersih |
| `cargo test` | 88 unit lulus, 1 diabaikan (provider nyata); 3 test paritas i18n lulus |
| `cargo clippy --all-targets -- -D warnings` | bersih |
| `npm run tauri build` | sukses, MSI + NSIS |

Ukuran keluaran `npm run tauri build`:

| Berkas | Ukuran |
|---|---|
| `arxseus-monitor.exe` | 5.453.824 B (5,20 MiB) |
| `ArxseusMonitor_0.1.0_x64_en-US.msi` | 5.787.648 B (5,52 MiB) |
| `ArxseusMonitor_0.1.0_x64-setup.exe` | 4.015.012 B (3,83 MiB) |

Startup build rilis (cache hangat, tiga kali): 526 ms, 342 ms, 327 ms sampai
jendela `ArxseusMonitor` terlihat — memenuhi NFR < 2 s. Binary hasil build
memuat resource ikon logo baru (D41), bukan ikon Tauri bawaan.

## Verifikasi antarmuka (CDP pada build rilis, `http://tauri.localhost/`)

Viewport CSS 411×625, DPR 1,68.

- Tujuh tab dirender tanpa status memuat atau galat; tidak ada tombol
  "Tanya PC"/"Ask" (`hasAsk=false`).
- Tidak ada overflow horizontal di panel mana pun (`scrollWidth - clientWidth = 0`).
- Ganti bahasa EN ↔ ID tersimpan dan seluruh teks berubah.
- Rekaman sesi 25 detik tersimpan, daftar sesi memuat entri, dan replay
  menampilkan FPS/CPU/GPU/RAM/daya per detik.
- Tes kecepatan (Cloudflare): 65,5 Mbps unduh, 15,2 Mbps unggah, latensi 40 ms,
  jitter 17 ms.

## Overlay game

- Dibuat saat startup dengan `overlayEnabled=true`, dan dibuat saat aplikasi
  sudah berjalan lewat `save_settings` (jalur yang sebelumnya membeku).
- Jendela `ArxseusMonitor Overlay`: `IsWindowVisible=true`,
  `WS_EX_TOPMOST=true`, `WS_EX_TRANSPARENT=true` (tembus klik).
- Isi terbaca: `FPS 60 · 6,9 ms / CPU–GPU 24%/17% / CPU 28 °C / GPU 48 °C`,
  font 14 px, latar transparan.
- Mematikan lewat setelan menyembunyikan jendela (`IsWindowVisible=false`).

### Bug yang ditemukan dan diperbaiki

Menyalakan overlay pertama kali saat aplikasi berjalan membekukan aplikasi:
`save_settings` sinkron berjalan di thread utama, sementara
`WebviewWindowBuilder::build` menunggu thread yang sama. Perbaikan:

- `save_settings` dijadikan `async fn` sehingga tidak memblokir event loop;
- toggle overlay dari menu tray dijadwalkan lewat `tauri::async_runtime::spawn`.

Sesudah perbaikan, `save_settings` selesai dalam ±82 ms, overlay muncul, dan UI
tetap responsif. `cargo clippy -D warnings` dan `cargo build --release` bersih.

## Tray dan single instance (build rilis)

| Yang diperiksa | Hasil |
|---|---|
| Tooltip (UIA) | 3 baris: `ArxseusMonitor Waspada - Memori hampir penuh. / CPU 12,6% · RAM 84,7% / Suhu CPU 27,9 °C` |
| `WM_CLOSE` | `IsWindowVisible=false`, proses tetap 1, PID sama |
| Instance kedua | keluar `exit 0` < 1 s, jumlah proses tetap 1, PID sama, jendela instance pertama muncul |
| Log instance kedua | `[app] instance kedua terdeteksi: tampilkan jendela yang ada` |
| `--simulate-missing-temp` lewat instance kedua | log `semua sumber suhu dimatikan`; `cpuTemp` dan `gpuTemp` `null`, `overall=safe` |

Catatan alat uji: `GetClickablePoint` pada ikon tray gagal ("no clickable
point") dan pola UIA yang diekspos hanya `ScrollItemPattern`, sehingga klik kiri
dan menu tray tidak dapat diotomasi ulang pada sesi ini. Jalur klik kiri dan
menu tray sudah lulus pada Fase 4 (`docs/black-box.md` B5/B6) dengan build yang
sama arsitekturnya; yang berubah hanya isi menu (tambah item Overlay).

## Helper dan sensor

| Kondisi | Hasil |
|---|---|
| Helper berjalan (4 Des) | `driverOk=true`, CPU 76 °C / 48,8 W / 3774 MHz, kipas 2575 RPM, FPS ETW aktif |
| Helper berjalan (5 Des) | `driverOk=false`, suhu core `null`; FPS ETW aktif (`LogiOptionsMgr.exe`, 266 FPS) |
| Penyebab 5 Des | Defender memblokir `R0ArxseusHelper.sys` (WinRing0 tidak ditandatangani), service error 7000 |
| Tanpa helper | suhu CPU `unknown` atau zona termal; tidak ada angka 0 °C palsu |
| GPU | NVML tetap memberi 47 °C tanpa helper |

Blokir driver adalah batasan lingkungan/signing, bukan kegagalan aplikasi:
untuk demo perlu pengecualian Defender atau driver bertanda tangan.

## Batasan yang tetap terbuka

1. **Baterai** belum diuji pada perangkat keras (mesin uji desktop tanpa baterai);
   yang terbukti hanya `battery: null` tanpa panic.
2. **Overlay** belum diuji pada beragam game/anti-cheat dan tidak tampil pada
   fullscreen eksklusif (hanya borderless/windowed).
3. **Uji responden/SUS dibatalkan** (D27); kriteria `DESIGN.md` §5 nomor 3–4
   tetap tanpa data.
4. **WebView2** membuka 2 koneksi TLS ke Microsoft; backend Rust dan frontend
   sendiri 0 request (`docs/jaringan.md`).
