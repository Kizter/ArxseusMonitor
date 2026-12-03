# Pembaruan Desember 2026 — fitur tambahan

Status: **kode ditulis, belum dikompilasi dan belum diuji di perangkat keras.**
Sandbox penulisan tidak punya toolchain Rust maupun .NET dan tidak ada akses
jaringan, jadi yang sudah diperiksa hanya:

- `tsc --noEmit` (mode strict) pada seluruh `src/` dengan stub tipe untuk React/Tauri → bersih;
- kunci i18n: 409 kunci ID = 409 kunci EN, semua kunci yang dipakai kode TS dan
  yang dikirim Rust (`analysis.rs`, `session.rs`, `storage.rs`, `battery.rs`)
  tersedia, dan nama parameter template cocok dengan yang dikirim Rust.

Karena itu tidak ada klaim pengukuran di sini. Sebelum dipakai sebagai bukti
sidang, jalankan urutan di bawah dan catat hasilnya.

## Urutan verifikasi

1. `cd src-tauri && cargo test` — banyak tes baru (energi, sesi, analisis,
   storage, baterai, model). Perbaiki galat kompilasi bila ada; kode ditulis
   tanpa compiler.
2. `cargo clippy --all-targets -- -D warnings`.
3. `npm run build:helper` (butuh .NET SDK 6+). Bila versi paket NuGet
   (`LibreHardwareMonitorLib` 0.9.4, `TraceEvent` 3.1.16) sudah usang, naikkan
   di `helper/ArxseusHelper/ArxseusHelper.csproj`.
4. `npm run tauri dev`, lalu:
   - Pengaturan → nyalakan **Driver LibreHardwareMonitor** → UAC → suhu CPU
     harus berlabel "LibreHardwareMonitor (driver)". Bandingkan dengan HWiNFO.
   - Tanpa helper: suhu CPU berlabel "Zona termal Windows (perkiraan)" atau
     "tidak tersedia" — keduanya benar.
   - Tab Game: jalankan game DirectX (borderless) → FPS muncul; bandingkan dengan
     overlay game itu sendiri/PresentMon. Rekam sesi, buka replay.
   - Overlay: nyalakan dari tab Game atau menu tray; pastikan tembus klik.
   - Tab Daya: butuh daya terukur (helper atau GPU NVIDIA); tanpa itu tampil
     "tidak ada sensor daya".
   - Soak test ulang (`docs/soak-test.md`) karena thread `perf-wmi` menambah
     query WMI tiap 4 detik; target CPU idle < 2% tetap harus dibuktikan.
5. Mesin laptop: periksa kesehatan baterai dan daya dari baterai.

## Risiko yang paling mungkin muncul

| Area | Risiko |
|---|---|
| Rust | Galat kompilasi kecil (tipe/borrow), terutama `runtime.rs` (builder jendela overlay) dan `perf_worker.rs` (field WMI `uint64`) |
| WMI | Nama properti/kelas bisa berbeda per edisi Windows; query gagal → bagian itu kosong dan tercatat di `errors`/`notes` |
| Helper | API `LibreHardwareMonitorLib`/`TraceEvent` pada versi yang lebih baru; driver bisa diblokir Memory Integrity atau antivirus |
| FPS | Hanya DXGI/D3D9; proses terdepan dipilih sebagai "game" |
| Sesi | "1% low" hanya perkiraan dari p99 per detik |
