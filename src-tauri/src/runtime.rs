//! Bagian Tauri: tray, jendela, command IPC, dan penyambungan poller.
//!
//! Semua teks yang terlihat pengguna berasal dari frontend. Rust hanya
//! mengirim `level` dan `reasonKey`; label menu dan tooltip dikirim balik oleh
//! React lewat `configure_tray` / `set_tray_tooltip` saat bahasa berubah.

use crate::analysis::{self, Bottleneck, PerfAnalysis};
use crate::energy::EnergyReport;
use crate::health::Level;
use crate::hwinfo;
use crate::hwinfo::battery::BatteryHealth;
use crate::hwinfo::cache::CacheReport;
use crate::hwinfo::netspeed::SpeedResult;
use crate::hwinfo::specs::Specs;
use crate::hwinfo::storage::StorageScan;
use crate::monitor::model::{Snapshot, now_ms};
use crate::monitor::poller::{self, MonitorHandle, SharedState};
use crate::sensors::helper::{self, HelperStatus};
use crate::sensors::perf_worker;
use crate::session::{self, SessionFile, SessionHeader};
use crate::settings::{self, OverlayCorner, Settings};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

pub const TRAY_ID: &str = "main";
pub const WINDOW_LABEL: &str = "main";
pub const OVERLAY_LABEL: &str = "overlay";

const MENU_OVERLAY: &str = "overlay";
const MENU_OPEN: &str = "open";
const MENU_SETTINGS: &str = "settings";
const MENU_QUIT: &str = "quit";

/// State yang dibagi antara poller, command, dan tray.
pub struct Runtime {
    settings: Mutex<Settings>,
    snapshot: Mutex<Option<Snapshot>>,
    monitor: Mutex<Option<MonitorHandle>>,
    /// Mode demo: paksa semua sumber suhu nonaktif (DESIGN.md §10 butir 5).
    /// Bisa dinyalakan belakangan lewat instance kedua yang membawa flag.
    simulate_missing_temp: AtomicBool,
    /// Level ikon tray terakhir, supaya ikon tidak digambar ulang tiap 2 detik.
    last_level: AtomicU8,
    /// Riwayat, pelacak daya, dan perekam sesi; bertahan saat poller di-restart.
    shared: Arc<SharedState>,
}

impl Runtime {
    pub fn new(settings: Settings, simulate_missing_temp: bool) -> Self {
        Self {
            settings: Mutex::new(settings),
            snapshot: Mutex::new(None),
            monitor: Mutex::new(None),
            simulate_missing_temp: AtomicBool::new(simulate_missing_temp),
            last_level: AtomicU8::new(UNSET_LEVEL),
            shared: Arc::new(SharedState::new()),
        }
    }
}

const UNSET_LEVEL: u8 = u8::MAX;

fn level_code(level: Level) -> u8 {
    match level {
        Level::Unknown => 0,
        Level::Safe => 1,
        Level::Warn => 2,
        Level::Danger => 3,
    }
}

/// Label menu tray. Dikirim frontend agar tetap bilingual.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrayLabels {
    pub open: String,
    pub overlay: String,
    pub settings: String,
    pub quit: String,
}

// ---------------------------------------------------------------- tray icon

/// Ikon tray: ubin membulat berwarna status dengan lambang produk putih di
/// tengahnya. Warna tetap sinyal level (aman/waspada/bahaya/tidak diketahui),
/// bentuk ubin menyimpan identitas merek. Dua topeng alpha 32x32 disimpan mentah
/// agar tidak perlu decoder PNG saat runtime.
pub fn tray_icon(level: Level) -> Image<'static> {
    const SIZE: u32 = 32;
    const TILE: &[u8] = include_bytes!("../icons/tray-tile.alpha");
    const GLYPH: &[u8] = include_bytes!("../icons/tray-glyph.alpha");

    let (r, g, b) = match level {
        Level::Safe => (34, 197, 94),
        Level::Warn => (245, 158, 11),
        Level::Danger => (239, 68, 68),
        Level::Unknown => (148, 163, 184),
    };

    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];

    for index in 0..(SIZE * SIZE) as usize {
        let tile = TILE[index] as f32 / 255.0;
        let glyph = GLYPH[index] as f32 / 255.0;
        // Putih di atas ubin berwarna, lalu ubin di atas latar transparan.
        let alpha = glyph + tile * (1.0 - glyph);
        if alpha <= 0.0 {
            continue;
        }

        let blend = |colour: u8| {
            let value = (255.0 * glyph + colour as f32 * tile * (1.0 - glyph)) / alpha;
            value.round().clamp(0.0, 255.0) as u8
        };

        rgba[index * 4] = blend(r);
        rgba[index * 4 + 1] = blend(g);
        rgba[index * 4 + 2] = blend(b);
        rgba[index * 4 + 3] = (alpha * 255.0).round() as u8;
    }

    Image::new_owned(rgba, SIZE, SIZE)
}

fn update_tray(app: &AppHandle, snapshot: &Snapshot) {
    let runtime = app.state::<Runtime>();
    let code = level_code(snapshot.overall);

    if runtime.last_level.swap(code, Ordering::Relaxed) == code {
        return;
    }

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon(Some(tray_icon(snapshot.overall)));
    }
}

// ------------------------------------------------------------ window helper

/// Tampilkan jendela di pojok kanan bawah area kerja, seperti menempel pada
/// tray. Perhitungan dilakukan manual supaya tidak perlu plugin tambahan.
pub fn show_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
        return;
    };

    place_window(&window);
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

fn place_window(window: &WebviewWindow) {
    let Ok(Some(monitor)) = window.current_monitor() else {
        return;
    };

    let area = monitor.size();
    let origin = monitor.position();
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window
        .outer_size()
        .unwrap_or_else(|_| PhysicalSize::new((460.0 * scale) as u32, (700.0 * scale) as u32));

    // 12 px dari tepi kanan, 56 px dari bawah (perkiraan taskbar Windows).
    let margin = (12.0 * scale) as i32;
    let taskbar = (56.0 * scale) as i32;

    let x = origin.x + area.width as i32 - size.width as i32 - margin;
    let y = origin.y + area.height as i32 - size.height as i32 - taskbar;

    let _ = window.set_position(PhysicalPosition::new(x.max(origin.x), y.max(origin.y)));
}

// ------------------------------------------------------------------ overlay

/// Jumlah baris overlay sesuai pilihan pengguna (minimal satu).
fn overlay_rows(settings: &Settings) -> u32 {
    [
        settings.overlay_fps,
        settings.overlay_load,
        settings.overlay_cpu_temp,
        settings.overlay_gpu_temp,
    ]
    .iter()
    .filter(|on| **on)
    .count()
    .max(1) as u32
}

/// Overlay: jendela transparan, selalu di atas, dan tembus klik. Hanya tampil di
/// atas game mode **borderless/windowed**; game fullscreen eksklusif menimpanya
/// (batasan semua overlay non-hook, dicatat di README).
fn build_overlay(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window =
        WebviewWindowBuilder::new(app, OVERLAY_LABEL, WebviewUrl::App("index.html".into()))
            .title("ArxseusMonitor Overlay")
            .inner_size(230.0, 100.0)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .visible(false)
            .build()?;

    let _ = window.set_ignore_cursor_events(true);
    Ok(window)
}

fn layout_overlay(window: &WebviewWindow, settings: &Settings) {
    let rows = overlay_rows(settings);
    let (width, height) = (230.0_f64, 18.0 + 22.0 * f64::from(rows));
    let _ = window.set_size(LogicalSize::new(width, height));

    let monitor = window
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };

    let scale = window.scale_factor().unwrap_or(1.0);
    let (w, h) = ((width * scale) as i32, (height * scale) as i32);
    let area = monitor.size();
    let origin = monitor.position();
    let margin = (16.0 * scale) as i32;
    let taskbar = (56.0 * scale) as i32;

    let right = origin.x + area.width as i32 - w - margin;
    let bottom = origin.y + area.height as i32 - h - taskbar;
    let (x, y) = match settings.overlay_corner {
        OverlayCorner::Tl => (origin.x + margin, origin.y + margin),
        OverlayCorner::Tr => (right, origin.y + margin),
        OverlayCorner::Bl => (origin.x + margin, bottom),
        OverlayCorner::Br => (right, bottom),
    };

    let _ = window.set_position(PhysicalPosition::new(x, y));
}

/// Samakan jendela overlay dengan settings (idempotent).
pub fn apply_overlay(app: &AppHandle, settings: &Settings) {
    let existing = app.get_webview_window(OVERLAY_LABEL);

    if !settings.overlay_enabled {
        if let Some(window) = existing {
            let _ = window.hide();
        }
        return;
    }

    let window = match existing {
        Some(window) => window,
        None => match build_overlay(app) {
            Ok(window) => window,
            Err(error) => {
                eprintln!("[overlay] gagal membuat jendela: {error}");
                return;
            }
        },
    };

    let _ = window.set_ignore_cursor_events(true);
    let _ = window.set_always_on_top(true);
    layout_overlay(&window, settings);
    let _ = window.show();
}

fn toggle_overlay(app: &AppHandle) {
    // Menu handler berjalan di thread utama. Membuat jendela baru dari sana
    // memblokir event loop (WebView2 menunggu thread yang sama), jadi kerjakan
    // di thread lain supaya build() bisa menunggu thread utama dengan aman.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut next = app
            .state::<Runtime>()
            .settings
            .lock()
            .map(|settings| settings.clone())
            .unwrap_or_default();
        next.overlay_enabled = !next.overlay_enabled;

        if let Err(error) = apply_settings(&app, next) {
            eprintln!("[overlay] gagal menyimpan: {error}");
        }
    });
}

// ------------------------------------------------------------------- helper

fn find_helper_exe(app: &AppHandle) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(dir) = app.path().resource_dir() {
        candidates.push(dir.join("helper").join(helper::EXE_NAME));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("helper").join(helper::EXE_NAME));
    }
    // Mode dev: helper dibangun ke `src-tauri/helper`.
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("helper")
            .join(helper::EXE_NAME),
    );

    candidates.into_iter().find(|path| path.is_file())
}

/// Nyalakan/matikan helper sesuai settings. UAC muncul di sini, jadi
/// peluncuran dilakukan di thread latar.
pub fn apply_helper(app: &AppHandle, settings: &Settings) {
    let out = helper::default_out_path();

    if !settings.use_lhm_driver {
        helper::request_stop(&out);
        helper::set_last_error(None);
        return;
    }

    let Some(exe) = find_helper_exe(app) else {
        helper::set_last_error(Some(
            "ArxseusHelper.exe tidak ditemukan; bangun dulu dengan npm run build:helper"
                .to_string(),
        ));
        return;
    };

    std::thread::spawn(move || {
        if let Err(error) = helper::launch(&exe, &out) {
            eprintln!("[helper] {error}");
        }
    });
}

fn finish_work_on_exit(app: &AppHandle) {
    let runtime = app.state::<Runtime>();
    let offset = perf_worker::utc_offset_min();

    if let Ok(mut energy) = runtime.shared.energy.lock() {
        let _ = energy.flush(now_ms(), offset);
    }
    // Sesi yang sedang direkam ikut disimpan, bukan hilang.
    if let Ok(mut recorder) = runtime.shared.recorder.lock() {
        let _ = recorder.stop(now_ms());
    }
}

fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        show_window(app);
    }
}

// ------------------------------------------------------------------- wiring

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_icon(Level::Unknown))
        .tooltip("ArxseusMonitor")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_OPEN => show_window(app),
            MENU_OVERLAY => toggle_overlay(app),
            MENU_SETTINGS => {
                show_window(app);
                let _ = app.emit("open-settings", ());
            }
            MENU_QUIT => {
                println!("[app] keluar dari menu tray");
                finish_work_on_exit(app);
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

fn spawn_monitor(
    app: &AppHandle,
    settings: Settings,
    simulate_missing_temp: bool,
) -> MonitorHandle {
    let handle = app.clone();
    let shared = Arc::clone(&app.state::<Runtime>().shared);

    // FPS di overlay terasa mati bila diperbarui tiap 5 detik: saat overlay
    // menyala, polling dipercepat ke 1 detik.
    let mut effective = settings;
    if effective.overlay_enabled {
        effective.interval_secs = 1;
    }

    poller::spawn(effective, simulate_missing_temp, shared, move |snapshot| {
        let runtime = handle.state::<Runtime>();
        if let Ok(mut cache) = runtime.snapshot.lock() {
            *cache = Some(snapshot.clone());
        }

        update_tray(&handle, &snapshot);
        let _ = handle.emit("snapshot", &snapshot);
    })
}

fn restart_monitor(app: &AppHandle, settings: &Settings) {
    let runtime = app.state::<Runtime>();

    if let Ok(mut slot) = runtime.monitor.lock()
        && let Some(handle) = slot.take()
    {
        // `stop()` menunggu thread selesai; jangan lakukan di UI thread.
        std::thread::spawn(move || drop(handle));
    }

    let handle = spawn_monitor(
        app,
        settings.clone(),
        runtime.simulate_missing_temp.load(Ordering::SeqCst),
    );
    if let Ok(mut slot) = runtime.monitor.lock() {
        *slot = Some(handle);
    }
}

/// Dipanggil `tauri-plugin-single-instance` saat instance kedua dijalankan.
///
/// Argumen instance kedua ikut dibaca: `--simulate-missing-temp` harus berlaku
/// juga saat aplikasi sudah lama hidup di tray (mis. jendela demo sidang lupa
/// ditutup lebih dulu). Tanpa ini flag tersebut diam-diam tidak berefek.
pub fn on_second_instance(app: &AppHandle, args: &[String]) {
    println!("[app] instance kedua terdeteksi: tampilkan jendela yang ada");

    let runtime = app.state::<Runtime>();
    let wants_simulation = args.iter().any(|arg| arg == "--simulate-missing-temp");

    if wants_simulation && !runtime.simulate_missing_temp.swap(true, Ordering::SeqCst) {
        println!("[app] instance kedua meminta mode simulasi: semua sumber suhu dimatikan");

        let settings = runtime
            .settings
            .lock()
            .map(|settings| settings.clone())
            .unwrap_or_default();
        restart_monitor(app, &settings);
    }

    show_window(app);
}

/// Dipanggil dari `setup` Tauri.
pub fn init(app: &AppHandle, simulate_missing_temp: bool) -> tauri::Result<()> {
    let settings = settings::load(&settings::default_path());
    if simulate_missing_temp {
        println!("[app] mode simulasi: semua sumber suhu dimatikan");
    }
    app.manage(Runtime::new(settings.clone(), simulate_missing_temp));

    build_tray(app)?;
    restart_monitor(app, &settings);

    if settings.use_lhm_driver {
        apply_helper(app, &settings);
    }
    apply_overlay(app, &settings);

    if !settings.start_minimized {
        show_window(app);
    }

    Ok(())
}

// ----------------------------------------------------------------- commands

#[tauri::command]
pub fn get_snapshot(runtime: State<'_, Runtime>) -> Option<Snapshot> {
    runtime
        .snapshot
        .lock()
        .ok()
        .and_then(|snapshot| snapshot.clone())
}

#[tauri::command]
pub fn get_settings(runtime: State<'_, Runtime>) -> Settings {
    runtime
        .settings
        .lock()
        .map(|settings| settings.clone())
        .unwrap_or_default()
}

/// Simpan settings dan terapkan efek sampingnya: restart poller bila perlu,
/// nyalakan/matikan helper dan overlay, lalu beri tahu semua jendela.
pub fn apply_settings(app: &AppHandle, settings: Settings) -> Result<Settings, String> {
    let runtime = app.state::<Runtime>();
    let next = settings.sanitized();

    settings::save(&settings::default_path(), &next).map_err(|error| error.to_string())?;

    let previous = runtime
        .settings
        .lock()
        .map(|current| current.clone())
        .unwrap_or_default();

    if let Ok(mut current) = runtime.settings.lock() {
        *current = next.clone();
    }

    let needs_restart = previous.interval_secs != next.interval_secs
        || previous.temperature_source != next.temperature_source
        || previous.auto_session != next.auto_session
        || previous.other_watts != next.other_watts
        || previous.overlay_enabled != next.overlay_enabled;

    if needs_restart {
        restart_monitor(app, &next);
    }
    if previous.use_lhm_driver != next.use_lhm_driver {
        apply_helper(app, &next);
    }
    apply_overlay(app, &next);

    let _ = app.emit("settings-changed", &next);
    Ok(next)
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    // Harus async: command sinkron berjalan di thread utama, sedangkan membuat
    // jendela overlay dari thread itu membuat WebView2 menunggu event loop yang
    // sedang diblokir (aplikasi membeku saat overlay pertama kali dinyalakan).
    apply_settings(&app, settings)
}

/// Bangun ulang menu tray dengan label sesuai bahasa aktif.
#[tauri::command]
pub fn configure_tray(app: AppHandle, labels: TrayLabels) -> Result<(), String> {
    let open = MenuItem::with_id(&app, MENU_OPEN, &labels.open, true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let settings_item =
        MenuItem::with_id(&app, MENU_SETTINGS, &labels.settings, true, None::<&str>)
            .map_err(|error| error.to_string())?;
    let overlay = MenuItem::with_id(&app, MENU_OVERLAY, &labels.overlay, true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let quit = MenuItem::with_id(&app, MENU_QUIT, &labels.quit, true, None::<&str>)
        .map_err(|error| error.to_string())?;

    let menu = Menu::with_items(&app, &[&open, &overlay, &settings_item, &quit])
        .map_err(|error| error.to_string())?;

    let tray = app
        .tray_by_id(TRAY_ID)
        .ok_or_else(|| "ikon tray tidak ditemukan".to_string())?;

    tray.set_menu(Some(menu)).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_tray_tooltip(app: AppHandle, text: String) -> Result<(), String> {
    let tray = app
        .tray_by_id(TRAY_ID)
        .ok_or_else(|| "ikon tray tidak ditemukan".to_string())?;

    tray.set_tooltip(Some(text))
        .map_err(|error| error.to_string())
}

// ------------------------------------------------------ command pemindaian

/// Jalankan pekerjaan blocking (WMI, berkas) di luar thread UI.
async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_specs() -> Result<Specs, String> {
    blocking(hwinfo::specs::collect).await
}

#[tauri::command]
pub async fn get_storage_scan() -> Result<StorageScan, String> {
    blocking(hwinfo::storage::scan).await
}

#[tauri::command]
pub async fn get_battery_health() -> Result<BatteryHealth, String> {
    blocking(hwinfo::battery::read).await
}

#[tauri::command]
pub async fn get_cache_report() -> Result<CacheReport, String> {
    blocking(hwinfo::cache::report).await
}

#[tauri::command]
pub async fn open_cache_folder(key: String) -> Result<(), String> {
    blocking(move || hwinfo::cache::open_folder(&key)).await?
}

/// Tes kecepatan: hanya berjalan saat dipanggil pengguna (D32). Fase
/// ("latency" → "download" → "upload") dikirim lewat event `speedtest-progress`.
#[tauri::command]
pub async fn run_speed_test(app: AppHandle) -> Result<SpeedResult, String> {
    blocking(move || {
        hwinfo::netspeed::run(|phase| {
            let _ = app.emit("speedtest-progress", phase);
        })
    })
    .await
}

// -------------------------------------------------- command analisis & daya

#[tauri::command]
pub fn get_energy(runtime: State<'_, Runtime>) -> Result<EnergyReport, String> {
    let settings = runtime
        .settings
        .lock()
        .map_err(|_| "settings terkunci".to_string())?
        .clone();
    let current_w = runtime
        .snapshot
        .lock()
        .ok()
        .and_then(|snapshot| snapshot.as_ref().and_then(|s| s.power.total_w));
    let energy = runtime
        .shared
        .energy
        .lock()
        .map_err(|_| "pelacak daya terkunci".to_string())?;

    Ok(energy.report(
        now_ms(),
        perf_worker::utc_offset_min(),
        current_w,
        settings.tariff_per_kwh,
        &settings.currency,
    ))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisReport {
    pub performance: PerfAnalysis,
    pub bottleneck: Bottleneck,
    pub history_secs: u64,
}

#[tauri::command]
pub fn get_analysis(runtime: State<'_, Runtime>) -> Result<Option<AnalysisReport>, String> {
    let Some(snapshot) = runtime
        .snapshot
        .lock()
        .map_err(|_| "snapshot terkunci".to_string())?
        .clone()
    else {
        return Ok(None);
    };
    let history = runtime
        .shared
        .history
        .lock()
        .map_err(|_| "riwayat terkunci".to_string())?;

    Ok(Some(AnalysisReport {
        performance: analysis::analyze(&snapshot, &history),
        bottleneck: analysis::bottleneck(&snapshot, &history),
        history_secs: history.span_secs(analysis::HISTORY_CAP),
    }))
}

// ------------------------------------------------------ command sesi game

#[tauri::command]
pub async fn list_sessions() -> Result<Vec<SessionHeader>, String> {
    let dir = session::default_dir();
    blocking(move || session::list(&dir)).await
}

#[tauri::command]
pub async fn get_session(id: String) -> Result<SessionFile, String> {
    let dir = session::default_dir();
    blocking(move || session::load(&dir, &id)).await?
}

#[tauri::command]
pub async fn delete_session(id: String) -> Result<(), String> {
    let dir = session::default_dir();
    blocking(move || session::delete(&dir, &id)).await?
}

/// Mulai rekam manual. `false` bila sudah ada sesi berjalan.
#[tauri::command]
pub fn start_session(runtime: State<'_, Runtime>) -> Result<bool, String> {
    let game = runtime.snapshot.lock().ok().and_then(|snapshot| {
        snapshot
            .as_ref()
            .and_then(|s| s.fps.as_ref().map(|f| f.process.clone()))
    });
    let mut recorder = runtime
        .shared
        .recorder
        .lock()
        .map_err(|_| "perekam terkunci".to_string())?;

    Ok(recorder.start(now_ms(), game, false))
}

/// Hentikan rekaman; mengembalikan id sesi bila cukup panjang untuk disimpan.
#[tauri::command]
pub fn stop_session(runtime: State<'_, Runtime>) -> Result<Option<String>, String> {
    let mut recorder = runtime
        .shared
        .recorder
        .lock()
        .map_err(|_| "perekam terkunci".to_string())?;

    Ok(recorder.stop(now_ms()).map(|file| file.id))
}

// -------------------------------------------------------- command helper

#[tauri::command]
pub fn get_helper_status(app: AppHandle) -> HelperStatus {
    helper::status(find_helper_exe(&app).as_deref())
}

/// Nyalakan helper. Bila pengaturan sudah menyala (mis. UAC sebelumnya
/// dibatalkan) helper hanya dijalankan ulang; bila belum, menyimpan pengaturan
/// sudah memicu peluncuran (satu kali UAC, bukan dua).
#[tauri::command]
pub fn start_helper(app: AppHandle, runtime: State<'_, Runtime>) -> Result<(), String> {
    let mut settings = runtime
        .settings
        .lock()
        .map_err(|_| "settings terkunci".to_string())?
        .clone();

    if settings.use_lhm_driver {
        apply_helper(&app, &settings);
        return Ok(());
    }

    settings.use_lhm_driver = true;
    apply_settings(&app, settings).map(|_| ())
}

// --------------------------------------------------------------- lifecycle

/// Pasang perilaku jendela: tutup = sembunyi ke tray, bukan keluar.
pub fn handle_window_event(window: &tauri::Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        let _ = window.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(image: &Image<'_>, x: u32, y: u32) -> [u8; 4] {
        let index = ((y * image.width() + x) * 4) as usize;
        let rgba = image.rgba();
        [
            rgba[index],
            rgba[index + 1],
            rgba[index + 2],
            rgba[index + 3],
        ]
    }

    #[test]
    fn tray_icon_wears_the_product_mark_in_the_status_colour() {
        let image = tray_icon(Level::Safe);

        assert_eq!(image.width(), 32);
        assert_eq!(image.height(), 32);
        assert_eq!(image.rgba().len(), 32 * 32 * 4);

        // Bidang ubin tanpa lambang: warna status penuh.
        let tile = pixel(&image, 2, 16);
        assert_eq!(&tile[..3], &[34, 197, 94]);
        assert_eq!(tile[3], 255);

        // Bagian lambang: putih, bukan warna status.
        let mark = pixel(&image, 14, 4);
        assert_eq!(&mark[..3], &[255, 255, 255]);
        assert_eq!(mark[3], 255);

        // Sudut tetap transparan karena ubin membulat.
        assert_eq!(pixel(&image, 0, 0)[3], 0);
    }

    #[test]
    fn each_level_has_its_own_colour() {
        let colours = [
            pixel(&tray_icon(Level::Safe), 2, 16)[..3].to_vec(),
            pixel(&tray_icon(Level::Warn), 2, 16)[..3].to_vec(),
            pixel(&tray_icon(Level::Danger), 2, 16)[..3].to_vec(),
            pixel(&tray_icon(Level::Unknown), 2, 16)[..3].to_vec(),
        ];

        for (index, colour) in colours.iter().enumerate() {
            assert!(
                !colours[..index].contains(colour),
                "warna level {index} duplikat"
            );
        }
    }
}
