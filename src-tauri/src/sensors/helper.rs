//! Helper ber-driver: LibreHardwareMonitorLib + FPS lewat ETW.
//!
//! Helper adalah program kecil terpisah (`helper/ArxseusHelper`, C#/.NET
//! Framework 4.7.2) yang berjalan **sebagai administrator** karena driver
//! LibreHardwareMonitor butuh itu untuk membaca MSR/SMN (suhu core CPU) dan
//! karena sesi ETW untuk FPS butuh hak yang sama. Aplikasi utama tetap berjalan
//! tanpa admin (D30): helper hanya dijalankan bila pengguna menyalakannya di
//! Pengaturan, dan UAC muncul saat itu.
//!
//! Alurnya satu arah: helper menulis `helper.json` tiap detik (tulis ke berkas
//! sementara lalu ganti), provider ini hanya membaca. Tidak ada soket jaringan.
//! Data yang lebih tua dari 6 detik dianggap basi → provider gagal senyap →
//! fallback ke sumber suhu lain.

use crate::monitor::model::now_ms;
use crate::sensors::{
    FanInfo, FpsLive, FpsSecond, HelperLive, PartialMetrics, SensorError, SensorProvider,
    SensorResult, TempSource,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub const STALE_AFTER_MS: u64 = 6_000;
pub const EXE_NAME: &str = "ArxseusHelper.exe";

static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// Berkas keluaran helper. Dipakai bersama oleh aplikasi dan helper, jadi
/// lokasinya dikirim ke helper lewat argumen `--out`.
pub fn default_out_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(crate::settings::APP_DIR).join("helper.json")
}

/// Berkas penanda "berhenti": helper keluar saat berkas ini muncul. Dipakai
/// karena proses non-admin tidak boleh mematikan proses admin.
pub fn stop_file_path(out: &Path) -> PathBuf {
    let mut name = out.as_os_str().to_owned();
    name.push(".stop");
    PathBuf::from(name)
}

// ------------------------------------------------------------------ format

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelperFile {
    pub version: u32,
    /// Milidetik sejak epoch (UTC), jam helper.
    pub updated_at: u64,
    pub driver_ok: bool,
    pub cpu: HelperCpu,
    pub gpu: HelperGpu,
    pub fans: Vec<HelperFan>,
    pub board_temp_c: Option<f32>,
    pub storage: Vec<HelperStorage>,
    pub fps: Option<HelperFps>,
    pub fps_seconds: Vec<HelperFpsSecond>,
    pub fps_enabled: bool,
    pub fps_error: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelperCpu {
    pub temp_c: Option<f32>,
    pub power_w: Option<f32>,
    pub clock_mhz: Option<f32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelperGpu {
    pub name: Option<String>,
    pub temp_c: Option<f32>,
    pub load_pct: Option<f32>,
    pub power_w: Option<f32>,
    pub clock_mhz: Option<f32>,
    pub fan_pct: Option<f32>,
    pub vram_used_mb: Option<f32>,
    pub vram_total_mb: Option<f32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelperFan {
    pub name: String,
    pub rpm: Option<f32>,
    pub pct: Option<f32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelperLevel {
    pub name: String,
    pub value: f32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelperStorage {
    pub name: String,
    pub temp_c: Option<f32>,
    pub levels: Vec<HelperLevel>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelperFps {
    pub process: String,
    pub fps: f32,
    pub frame_ms_avg: f32,
    pub frame_ms_p99: f32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelperFpsSecond {
    pub t: u64,
    pub fps: f32,
    pub frames: u32,
    pub p99_ms: f32,
    pub max_ms: f32,
    pub process: String,
}

/// Baca dan urai berkas helper. Galat dikembalikan sebagai teks.
pub fn read_file(path: &Path) -> Result<HelperFile, String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str::<HelperFile>(&text).map_err(|error| format!("JSON helper rusak: {error}"))
}

pub fn is_fresh(file: &HelperFile, now: u64) -> bool {
    file.updated_at > 0 && now.saturating_sub(file.updated_at) <= STALE_AFTER_MS
}

// ---------------------------------------------------------------- provider

pub struct HelperProvider {
    path: PathBuf,
    /// Pakai suhu CPU dari helper? Mati bila pengguna memilih ACPI/Nonaktif.
    report_temps: bool,
    last_fps_t: u64,
}

impl HelperProvider {
    pub fn new(report_temps: bool) -> Self {
        Self::with_path(default_out_path(), report_temps)
    }

    pub fn with_path(path: PathBuf, report_temps: bool) -> Self {
        Self {
            path,
            report_temps,
            last_fps_t: 0,
        }
    }
}

impl SensorProvider for HelperProvider {
    fn name(&self) -> &'static str {
        "helper"
    }

    fn read(&mut self) -> SensorResult {
        let file = read_file(&self.path).map_err(|error| {
            SensorError::Unavailable(format!("helper belum berjalan ({error})"))
        })?;

        if !is_fresh(&file, now_ms()) {
            return Err(SensorError::Unavailable(
                "helper tidak memperbarui data (berhenti atau UAC ditolak)".into(),
            ));
        }

        let mb = 1024.0_f64 * 1024.0;
        let cpu_temp = if self.report_temps {
            file.cpu.temp_c
        } else {
            None
        };

        let fps = file
            .fps
            .as_ref()
            .filter(|fps| fps.fps > 0.5)
            .map(|fps| FpsLive {
                process: fps.process.clone(),
                fps: fps.fps,
                frame_ms_avg: fps.frame_ms_avg,
                frame_ms_p99: fps.frame_ms_p99,
            });

        // Hanya detik yang belum pernah dilihat, supaya perekam sesi tidak
        // menghitung ganda saat interval polling lebih lambat dari helper.
        let mut fps_seconds: Vec<FpsSecond> = file
            .fps_seconds
            .iter()
            .filter(|second| second.t > self.last_fps_t)
            .map(|second| FpsSecond {
                t: second.t,
                fps: second.fps,
                frames: second.frames,
                p99_ms: second.p99_ms,
                max_ms: second.max_ms,
                process: second.process.clone(),
            })
            .collect();
        fps_seconds.sort_by_key(|second| second.t);
        if let Some(last) = fps_seconds.last() {
            self.last_fps_t = last.t;
        }

        let fans = file
            .fans
            .iter()
            .map(|fan| FanInfo {
                name: fan.name.clone(),
                rpm: fan.rpm,
                pct: fan.pct,
            })
            .collect();

        Ok(PartialMetrics {
            cpu_temp_c: cpu_temp,
            cpu_temp_source: cpu_temp.map(|_| TempSource::Helper),
            cpu_power_w: file.cpu.power_w,
            cpu_clock_mhz: file.cpu.clock_mhz,
            gpu_name: file.gpu.name.clone(),
            gpu_temp_c: file.gpu.temp_c,
            gpu_load_pct: file.gpu.load_pct,
            gpu_power_w: file.gpu.power_w,
            gpu_clock_mhz: file.gpu.clock_mhz,
            gpu_fan_pct: file.gpu.fan_pct,
            gpu_vram_used_bytes: file.gpu.vram_used_mb.map(|v| (f64::from(v) * mb) as u64),
            gpu_vram_total_bytes: file.gpu.vram_total_mb.map(|v| (f64::from(v) * mb) as u64),
            fans,
            fps,
            fps_seconds,
            helper: Some(HelperLive {
                driver_ok: file.driver_ok,
                fps_enabled: file.fps_enabled,
                fps_error: file.fps_error.clone(),
            }),
            ..Default::default()
        })
    }
}

// --------------------------------------------------------------- kendali

/// Status helper untuk panel Pengaturan.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperStatus {
    /// Berkas `ArxseusHelper.exe` ditemukan di samping aplikasi.
    pub found: bool,
    /// Helper menulis data segar (berjalan dan driver dimuat).
    pub running: bool,
    pub driver_ok: bool,
    pub fps_enabled: bool,
    pub fps_error: Option<String>,
    pub last_error: Option<String>,
}

pub fn status(exe: Option<&Path>) -> HelperStatus {
    let mut status = HelperStatus {
        found: exe.is_some(),
        last_error: LAST_ERROR.lock().ok().and_then(|slot| slot.clone()),
        ..Default::default()
    };

    if let Ok(file) = read_file(&default_out_path())
        && is_fresh(&file, now_ms())
    {
        status.running = true;
        status.driver_ok = file.driver_ok;
        status.fps_enabled = file.fps_enabled;
        status.fps_error = file.fps_error;
    }

    status
}

pub fn set_last_error(message: Option<String>) {
    if let Ok(mut slot) = LAST_ERROR.lock() {
        *slot = message;
    }
}

#[cfg(windows)]
fn no_window(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW
    command.creation_flags(0x0800_0000)
}

#[cfg(not(windows))]
fn no_window(command: &mut Command) -> &mut Command {
    command
}

/// Jalankan helper. Mencoba langsung dulu (berhasil bila aplikasi sudah
/// elevated); galat 740 (`ERROR_ELEVATION_REQUIRED`) berarti perlu UAC, lalu
/// dialihkan ke `Start-Process -Verb RunAs`. Blokir sampai UAC dijawab, jadi
/// panggil dari thread latar.
pub fn launch(exe: &Path, out: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(stop_file_path(out));
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let parent_pid = std::process::id();

    let mut direct = Command::new(exe);
    direct
        .arg("--out")
        .arg(out)
        .arg("--parent")
        .arg(parent_pid.to_string());
    no_window(&mut direct);

    let result = match direct.spawn() {
        Ok(_) => Ok(()),
        Err(error) if error.raw_os_error() == Some(740) => launch_elevated(exe, out, parent_pid),
        Err(error) => Err(format!("helper tidak bisa dijalankan: {error}")),
    };

    set_last_error(result.as_ref().err().cloned());
    result
}

fn launch_elevated(exe: &Path, out: &Path, parent_pid: u32) -> Result<(), String> {
    // Kutip tunggal di PowerShell di-escape dengan menggandakannya.
    let quote = |path: &Path| path.to_string_lossy().replace('\'', "''");
    let arguments = format!("--out \"{}\" --parent {}", quote(out), parent_pid);
    let script = format!(
        "Start-Process -FilePath '{}' -ArgumentList '{}' -Verb RunAs -WindowStyle Hidden",
        quote(exe),
        arguments
    );

    let mut command = Command::new("powershell.exe");
    command.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]);
    no_window(&mut command);

    let output = command
        .output()
        .map_err(|error| format!("PowerShell tidak bisa dijalankan: {error}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err("UAC dibatalkan atau ditolak; helper tidak berjalan".to_string())
    }
}

/// Minta helper berhenti. Aman dipanggil walau helper tidak berjalan.
pub fn request_stop(out: &Path) {
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(stop_file_path(out), b"stop");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_minimal_helper_file() {
        let json = r#"{
            "updatedAt": 1000,
            "driverOk": true,
            "cpu": {"tempC": 61.5, "powerW": 22.0},
            "gpu": {"name": "RTX", "vramTotalMb": 8192},
            "fans": [{"name": "CPU Fan", "rpm": 1200}],
            "fps": {"process": "game.exe", "fps": 144.0, "frameMsAvg": 6.9, "frameMsP99": 9.1}
        }"#;

        let file: HelperFile = serde_json::from_str(json).expect("json valid");
        assert_eq!(file.cpu.temp_c, Some(61.5));
        assert_eq!(file.gpu.name.as_deref(), Some("RTX"));
        assert_eq!(file.fans.len(), 1);
        assert!(file.fps_seconds.is_empty(), "field hilang → default");
    }

    #[test]
    fn stale_data_is_not_fresh() {
        let file = HelperFile {
            updated_at: 10_000,
            ..Default::default()
        };
        assert!(is_fresh(&file, 10_000 + STALE_AFTER_MS));
        assert!(!is_fresh(&file, 10_000 + STALE_AFTER_MS + 1));
        assert!(
            !is_fresh(&HelperFile::default(), 5),
            "updatedAt 0 = belum ada data"
        );
    }

    #[test]
    fn missing_file_is_unavailable_not_a_panic() {
        let mut provider = HelperProvider::with_path(
            std::env::temp_dir().join("arxseus-no-such-helper.json"),
            true,
        );
        assert!(provider.read().is_err());
    }

    #[test]
    fn stop_file_sits_next_to_output() {
        let out = PathBuf::from("C:\\x\\helper.json");
        assert!(
            stop_file_path(&out)
                .to_string_lossy()
                .ends_with("helper.json.stop")
        );
    }
}
