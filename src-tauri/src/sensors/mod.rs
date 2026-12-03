//! Lapisan sensor.
//!
//! Setiap provider membaca satu kelompok metrik dan boleh gagal sendiri-sendiri.
//! Hasilnya digabung dengan prioritas tetap: provider yang lebih dipercaya
//! dijalankan lebih dulu, dan field yang sudah terisi tidak ditimpa.

pub mod breaker;
pub mod helper;
pub mod lhm_wmi;
pub mod nvml;
pub mod perf_worker;
pub mod sysinfo_provider;
pub mod thermal_counter;
pub mod thermal_wmi;

use crate::settings::TempPreference;
use serde::Serialize;
use std::time::{Duration, Instant};

/// Sumber data suhu. Ditampilkan di footer UI.
///
/// - `Helper`: LibreHardwareMonitorLib lewat helper ber-driver (suhu core asli).
/// - `Lhm`: aplikasi LibreHardwareMonitor yang berjalan sendiri (WMI).
/// - `Counter`: counter Windows "Thermal Zone Information" (tanpa admin, tetapi
///   zona termal ACPI, bukan suhu core).
/// - `Acpi`: WMI `MSAcpi_ThermalZoneTemperature` (biasanya butuh admin).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TempSource {
    Helper,
    Lhm,
    Counter,
    Acpi,
    Nvml,
}

/// Satu partisi / volume yang dilaporkan ke UI.
#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub removable: bool,
}

/// Satu kipas. `rpm`/`pct` boleh kosong salah satunya.
#[derive(Debug, Clone, Serialize)]
pub struct FanInfo {
    pub name: String,
    pub rpm: Option<f32>,
    pub pct: Option<f32>,
}

/// Kondisi baterai saat ini (bukan kesehatan jangka panjang).
#[derive(Debug, Clone, Serialize)]
pub struct BatteryLive {
    pub percent: Option<u8>,
    pub charging: bool,
    pub on_ac: bool,
    pub minutes_left: Option<u32>,
    /// Daya yang ditarik seluruh laptop dari baterai (W), hanya saat tidak dicas.
    pub discharge_w: Option<f32>,
}

/// FPS proses yang sedang di depan, dari helper (ETW Present).
#[derive(Debug, Clone, Serialize)]
pub struct FpsLive {
    pub process: String,
    pub fps: f32,
    pub frame_ms_avg: f32,
    pub frame_ms_p99: f32,
}

/// Ringkasan satu detik FPS, dipakai perekam sesi game.
#[derive(Debug, Clone, Serialize)]
pub struct FpsSecond {
    pub t: u64,
    pub fps: f32,
    pub frames: u32,
    pub p99_ms: f32,
    pub max_ms: f32,
    pub process: String,
}

/// Satu aplikasi (semua prosesnya digabung per nama).
#[derive(Debug, Clone, Serialize)]
pub struct ProcessInfo {
    pub name: String,
    pub count: u32,
    pub ram_bytes: u64,
    /// Jumlah pemakaian per-core (bisa > 100); dinormalisasi di `model.rs`.
    pub cpu_raw_pct: f32,
}

/// Counter kinerja Windows: cache RAM, kesibukan disk, commit.
#[derive(Debug, Clone, Default, Serialize)]
pub struct PerfInfo {
    pub disk_busy_pct: Option<f32>,
    pub disk_queue: Option<f32>,
    pub committed_pct: Option<f32>,
    pub pages_per_sec: Option<f32>,
    pub cache_bytes: Option<u64>,
    pub standby_bytes: Option<u64>,
    pub modified_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
}

/// Sensor storage dari helper (suhu + level seperti "Percentage Used").
#[derive(Debug, Clone, Serialize)]
pub struct StorageSensors {
    pub name: String,
    pub temp_c: Option<f32>,
    pub levels: Vec<(String, f32)>,
}

/// Status helper ber-driver, bila datanya segar.
#[derive(Debug, Clone, Default, Serialize)]
pub struct HelperLive {
    pub driver_ok: bool,
    pub fps_enabled: bool,
    pub fps_error: Option<String>,
}

/// Metrik parsial. Semua field opsional: `None` berarti "tidak terdeteksi",
/// bukan nol.
#[derive(Debug, Default, Clone, Serialize)]
pub struct PartialMetrics {
    pub cpu_brand: Option<String>,
    pub cpu_cores: Option<usize>,
    pub cpu_usage_pct: Option<f32>,
    pub ram_used_bytes: Option<u64>,
    pub ram_total_bytes: Option<u64>,
    pub uptime_secs: Option<u64>,
    pub cpu_temp_c: Option<f32>,
    pub cpu_temp_source: Option<TempSource>,
    pub gpu_name: Option<String>,
    pub gpu_temp_c: Option<f32>,
    pub disks: Vec<DiskInfo>,
    pub cpu_max_core_pct: Option<f32>,
    pub cpu_clock_mhz: Option<f32>,
    pub cpu_power_w: Option<f32>,
    pub gpu_load_pct: Option<f32>,
    pub gpu_vram_used_bytes: Option<u64>,
    pub gpu_vram_total_bytes: Option<u64>,
    pub gpu_clock_mhz: Option<f32>,
    pub gpu_power_w: Option<f32>,
    pub gpu_fan_pct: Option<f32>,
    pub fans: Vec<FanInfo>,
    pub battery: Option<BatteryLive>,
    pub fps: Option<FpsLive>,
    pub fps_seconds: Vec<FpsSecond>,
    pub processes: Vec<ProcessInfo>,
    pub perf: Option<PerfInfo>,
    pub helper: Option<HelperLive>,
}

impl PartialMetrics {
    /// Isi hanya field yang masih kosong. Provider yang dipanggil lebih dulu
    /// menang.
    pub fn merge(&mut self, other: PartialMetrics) {
        fn fill<T>(target: &mut Option<T>, value: Option<T>) {
            if target.is_none() {
                *target = value;
            }
        }

        fill(&mut self.cpu_brand, other.cpu_brand);
        fill(&mut self.cpu_cores, other.cpu_cores);
        fill(&mut self.cpu_usage_pct, other.cpu_usage_pct);
        fill(&mut self.ram_used_bytes, other.ram_used_bytes);
        fill(&mut self.ram_total_bytes, other.ram_total_bytes);
        fill(&mut self.uptime_secs, other.uptime_secs);
        fill(&mut self.cpu_temp_c, other.cpu_temp_c);
        fill(&mut self.cpu_temp_source, other.cpu_temp_source);
        fill(&mut self.gpu_name, other.gpu_name);
        fill(&mut self.gpu_temp_c, other.gpu_temp_c);
        fill(&mut self.cpu_max_core_pct, other.cpu_max_core_pct);
        fill(&mut self.cpu_clock_mhz, other.cpu_clock_mhz);
        fill(&mut self.cpu_power_w, other.cpu_power_w);
        fill(&mut self.gpu_load_pct, other.gpu_load_pct);
        fill(&mut self.gpu_vram_used_bytes, other.gpu_vram_used_bytes);
        fill(&mut self.gpu_vram_total_bytes, other.gpu_vram_total_bytes);
        fill(&mut self.gpu_clock_mhz, other.gpu_clock_mhz);
        fill(&mut self.gpu_power_w, other.gpu_power_w);
        fill(&mut self.gpu_fan_pct, other.gpu_fan_pct);
        fill(&mut self.battery, other.battery);
        fill(&mut self.fps, other.fps);
        fill(&mut self.perf, other.perf);
        fill(&mut self.helper, other.helper);

        if self.disks.is_empty() {
            self.disks = other.disks;
        }
        if self.fans.is_empty() {
            self.fans = other.fans;
        }
        if self.fps_seconds.is_empty() {
            self.fps_seconds = other.fps_seconds;
        }
        if self.processes.is_empty() {
            self.processes = other.processes;
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SensorError {
    #[error("WMI: {0}")]
    Wmi(#[from] wmi::WMIError),
    #[error("NVML: {0}")]
    Nvml(#[from] nvml_wrapper::error::NvmlError),
    #[error("sysinfo: {0}")]
    Sysinfo(String),
    #[error("{0}")]
    Unavailable(String),
}

pub type SensorResult = Result<PartialMetrics, SensorError>;

/// Terjemahkan HRESULT WMI yang sering muncul menjadi penyebab yang bisa
/// ditindaklanjuti. `None` berarti tidak ada pemetaan khusus.
pub fn wmi_error_hint(error: &wmi::WMIError) -> Option<&'static str> {
    use wmi::WMIError::HResultError;

    match error {
        HResultError { hres } => match *hres as u32 {
            0x8004_1003 => Some("butuh izin administrator"),
            0x8004_100E => Some("namespace tidak tersedia"),
            0x8004_1010 => Some("class tidak tersedia"),
            0x8004_1011 => Some("provider tidak bisa dijalankan"),
            _ => None,
        },
        _ => None,
    }
}

/// Pesan error WMI lengkap dengan petunjuk penyebab.
pub fn wmi_message(context: &str, error: &wmi::WMIError) -> String {
    match wmi_error_hint(error) {
        Some(hint) => format!("{context}: {hint} ({error})"),
        None => format!("{context}: {error}"),
    }
}

/// Kontrak semua provider. `&mut self` karena sebagian provider menyimpan
/// koneksi/handle.
pub trait SensorProvider {
    fn name(&self) -> &'static str;
    fn read(&mut self) -> SensorResult;
}

/// Hasil satu provider, termasuk durasi — dipakai untuk memutuskan interval
/// polling di Fase 2.
#[derive(Debug)]
pub struct ProviderReport {
    pub name: &'static str,
    pub elapsed: Duration,
    pub result: SensorResult,
}

#[derive(Debug)]
pub struct Probe {
    pub merged: PartialMetrics,
    pub reports: Vec<ProviderReport>,
}

/// Provider mana yang ikut dipanggil untuk preferensi suhu tertentu.
///
/// NVML selalu jalan karena ia satu-satunya sumber suhu GPU NVIDIA. Helper dan
/// `perf_wmi` selalu jalan juga (daya, kipas, FPS, proses, cache), tetapi suhu
/// CPU dari helper hanya dipakai bila preferensi `Auto`/`Lhm` (lihat
/// `providers_for`).
///
/// Mode simulasi (`--simulate-missing-temp`) mematikan **semua** sumber suhu,
/// termasuk NVML dan helper, supaya demo "sensor hilang" memperlihatkan dua
/// kartu suhu tanpa angka palsu.
pub fn provider_enabled(
    name: &str,
    preference: TempPreference,
    simulate_missing_temp: bool,
) -> bool {
    if simulate_missing_temp
        && matches!(
            name,
            "lhm_wmi" | "thermal_wmi" | "thermal_counter" | "nvml" | "helper"
        )
    {
        return false;
    }

    match name {
        "lhm_wmi" => matches!(preference, TempPreference::Auto | TempPreference::Lhm),
        "thermal_wmi" | "thermal_counter" => {
            matches!(preference, TempPreference::Auto | TempPreference::Acpi)
        }
        _ => true,
    }
}

/// Bangun provider sesuai preferensi. Urutan = prioritas penggabungan (yang
/// lebih dulu mengisi field menang): sumber suhu paling akurat lebih dulu.
pub fn providers_for(
    preference: TempPreference,
    simulate_missing_temp: bool,
) -> Vec<Box<dyn SensorProvider>> {
    let wants = |name: &str| provider_enabled(name, preference, simulate_missing_temp);
    let helper_temps = matches!(preference, TempPreference::Auto | TempPreference::Lhm);

    let mut list: Vec<Box<dyn SensorProvider>> = Vec::new();

    if wants("sysinfo") {
        list.push(Box::new(sysinfo_provider::SysinfoProvider::new()));
    }
    if wants("nvml") {
        list.push(Box::new(nvml::NvmlProvider::new()));
    }
    if wants("helper") {
        list.push(Box::new(helper::HelperProvider::new(helper_temps)));
    }
    if wants("lhm_wmi") {
        list.push(Box::new(lhm_wmi::LhmWmiProvider::new()));
    }
    if wants("perf_wmi") {
        list.push(Box::new(perf_worker::PerfWmiProvider::new()));
    }
    if wants("thermal_counter") {
        list.push(Box::new(thermal_counter::ThermalCounterProvider::new()));
    }
    if wants("thermal_wmi") {
        list.push(Box::new(thermal_wmi::ThermalWmiProvider::new()));
    }

    list
}

/// Semua provider dengan preferensi default (dipakai probe dan contoh).
pub fn default_providers() -> Vec<Box<dyn SensorProvider>> {
    providers_for(TempPreference::Auto, false)
}

/// Satu siklus baca. Menerima provider yang sudah ada supaya bisa dipakai
/// berulang tanpa membangun ulang koneksi (penting untuk poller).
pub fn collect_once(providers: &mut [Box<dyn SensorProvider>]) -> Probe {
    let mut merged = PartialMetrics::default();
    let mut reports = Vec::with_capacity(providers.len());

    for provider in providers.iter_mut() {
        let start = Instant::now();
        let result = provider.read();
        let elapsed = start.elapsed();

        if let Ok(metrics) = &result {
            merged.merge(metrics.clone());
        }

        reports.push(ProviderReport {
            name: provider.name(),
            elapsed,
            result,
        });
    }

    Probe { merged, reports }
}

/// Probe sekali pakai (cold start).
pub fn probe() -> Probe {
    collect_once(&mut default_providers())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_first_provider_value() {
        let mut merged = PartialMetrics {
            cpu_temp_c: Some(61.0),
            cpu_temp_source: Some(TempSource::Lhm),
            ..Default::default()
        };

        merged.merge(PartialMetrics {
            cpu_temp_c: Some(80.0),
            cpu_temp_source: Some(TempSource::Acpi),
            cpu_usage_pct: Some(12.5),
            ..Default::default()
        });

        assert_eq!(merged.cpu_temp_c, Some(61.0));
        assert_eq!(merged.cpu_temp_source, Some(TempSource::Lhm));
        assert_eq!(merged.cpu_usage_pct, Some(12.5));
    }

    #[test]
    fn merge_does_not_overwrite_disks() {
        let mut merged = PartialMetrics {
            disks: vec![DiskInfo {
                name: "C:".into(),
                mount: "C:\\".into(),
                total_bytes: 100,
                free_bytes: 50,
                removable: false,
            }],
            ..Default::default()
        };

        merged.merge(PartialMetrics {
            disks: vec![DiskInfo {
                name: "D:".into(),
                mount: "D:\\".into(),
                total_bytes: 200,
                free_bytes: 20,
                removable: false,
            }],
            ..Default::default()
        });

        assert_eq!(merged.disks.len(), 1);
        assert_eq!(merged.disks[0].name, "C:");
    }

    #[test]
    fn maps_common_wmi_hresults() {
        let access_denied = wmi::WMIError::HResultError {
            hres: 0x8004_1003u32 as i32,
        };
        assert_eq!(
            wmi_error_hint(&access_denied),
            Some("butuh izin administrator")
        );

        let invalid_namespace = wmi::WMIError::HResultError {
            hres: 0x8004_100Eu32 as i32,
        };
        assert_eq!(
            wmi_error_hint(&invalid_namespace),
            Some("namespace tidak tersedia")
        );
        assert!(wmi_message("buka ROOT\\WMI", &access_denied).contains("administrator"));
    }
}
