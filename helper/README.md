# ArxseusHelper

Program kecil berhak administrator yang membaca sensor lewat
**LibreHardwareMonitorLib** (driver) dan menghitung **FPS** lewat ETW. Aplikasi
utama sendiri tetap berjalan **tanpa admin**; helper hanya jalan bila pengguna
menyalakan "Driver LibreHardwareMonitor" di Pengaturan (UAC muncul saat itu).

## Membangun

```powershell
npm run build:helper     # butuh .NET SDK 6+; hasil ke src-tauri/helper
```

## Kontrak

- Argumen: `--out <helper.json> --parent <pid>`.
- Menulis `<helper.json>` tiap detik (atomik). Skema dibaca
  `src-tauri/src/sensors/helper.rs` (`HelperFile`).
- Berhenti bila proses induk keluar atau `<helper.json>.stop` muncul.
- Tanpa soket jaringan. Nilai yang tidak terbaca ditulis `null`, bukan 0.

## Yang diukur dan batasannya

| Data | Sumber | Catatan |
|---|---|---|
| Suhu CPU | LHM: Package / Tctl-Tdie → Core Max → Core Average | butuh driver |
| Daya CPU/GPU, clock, kipas | LHM | tergantung dukungan chipset/Super I/O |
| Suhu + sisa umur storage | LHM (SMART/NVMe log) | |
| FPS, frame-time p99 | ETW DXGI `Present_Start` (42), D3D9 `Present` (1) | game Vulkan/OpenGL murni tidak terhitung |

`LibreHardwareMonitorLib` 0.9.4 dan `TraceEvent` 3.1.16 dipakai saat ditulis;
naikkan versi di `.csproj` bila ada rilis baru, lalu uji ulang di mesin target.
