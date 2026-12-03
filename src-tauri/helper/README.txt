Folder ini diisi oleh `npm run build:helper` (lihat ../../helper/README.md):
ArxseusHelper.exe + LibreHardwareMonitorLib.dll + dependensinya.

Berkas ini sengaja ada supaya `bundle.resources: ["helper/*"]` di tauri.conf.json
selalu menemukan setidaknya satu berkas, bahkan sebelum helper dibangun.
Tanpa helper, aplikasi tetap berjalan penuh; hanya suhu core CPU, kipas, daya
CPU, dan FPS yang tidak tersedia.
