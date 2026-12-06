//! Pembacaan WMI yang berat, dipindah ke satu thread latar.
//!
//! Counter kinerja (cache RAM, kesibukan disk), daftar proses, baterai, dan zona
//! termal butuh beberapa query WMI per putaran — total bisa melewati anggaran
//! 300 ms per provider (DESIGN.md §9, D15). Karena itu semuanya dibaca di thread
//! ini tiap 4 detik dan hasil terakhirnya disimpan di `PerfShared`; provider di
//! poller hanya menyalin (mikrodetik) dan tidak pernah memblokir.
//!
//! Thread ini satu per proses (`OnceLock`) dan hidup sampai aplikasi keluar.
//! Koneksi WMI dibuat di thread ini, bukan di thread lain (koneksi WMI tidak
//! `Send`, lihat D21).

use crate::monitor::model::now_ms;
use crate::sensors::{
    BatteryLive, PartialMetrics, PerfInfo, ProcessInfo, SensorError, SensorProvider, SensorResult,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use wmi::WMIConnection;

const PERIOD: Duration = Duration::from_secs(4);
const STALE_AFTER_MS: u64 = 20_000;
const CIMV2: &str = "ROOT\\CIMV2";
const MAX_PROCESSES: usize = 20;
/// Sentinel WMI untuk "waktu tersisa tidak diketahui".
const UNKNOWN_RUNTIME: u32 = 71_582_788;

#[derive(Debug, Default, Clone)]
pub struct PerfShared {
    /// 0 = putaran pertama belum selesai.
    pub updated_ms: u64,
    pub perf: Option<PerfInfo>,
    pub processes: Vec<ProcessInfo>,
    pub battery: Option<BatteryLive>,
    pub thermal_c: Option<f32>,
    /// Selisih zona waktu lokal terhadap UTC dalam menit (sudah termasuk DST).
    pub utc_offset_min: i32,
}

static SHARED: OnceLock<Arc<Mutex<PerfShared>>> = OnceLock::new();

/// State bersama; memulai thread pembaca pada pemanggilan pertama.
pub fn shared() -> Arc<Mutex<PerfShared>> {
    SHARED
        .get_or_init(|| {
            let shared = Arc::new(Mutex::new(PerfShared::default()));
            let worker = Arc::clone(&shared);
            let _ = thread::Builder::new()
                .name("perf-wmi".into())
                .spawn(move || run(worker));
            shared
        })
        .clone()
}

pub fn utc_offset_min() -> i32 {
    shared()
        .lock()
        .map(|state| state.utc_offset_min)
        .unwrap_or(0)
}

// ------------------------------------------------------------------ baris WMI

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MemoryRow {
    cache_bytes: Option<u64>,
    standby_cache_normal_priority_bytes: Option<u64>,
    standby_cache_reserve_bytes: Option<u64>,
    standby_cache_core_bytes: Option<u64>,
    modified_page_list_bytes: Option<u64>,
    free_and_zero_page_list_bytes: Option<u64>,
    percent_committed_bytes_in_use: Option<u32>,
    pages_persec: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DiskRow {
    percent_disk_time: Option<u64>,
    current_disk_queue_length: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ProcessRow {
    name: Option<String>,
    working_set_private: Option<u64>,
    percent_processor_time: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ThermalRow {
    temperature: Option<u32>,
    high_precision_temperature: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BatteryRow {
    estimated_charge_remaining: Option<u16>,
    battery_status: Option<u16>,
    estimated_run_time: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BatteryFlowRow {
    discharging: Option<bool>,
    discharge_rate: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ClockRow {
    current_time_zone: Option<i16>,
}

fn query<T: serde::de::DeserializeOwned>(namespace: &str, sql: &str) -> Option<Vec<T>> {
    let connection = WMIConnection::with_namespace_path(namespace).ok()?;
    connection.raw_query(sql).ok()
}

// ------------------------------------------------------------------- logika

/// Nama proses di counter kinerja memakai akhiran `#N` untuk duplikat
/// (`chrome#3`). Dibuang agar semua proses satu aplikasi digabung.
pub fn clean_process_name(raw: &str) -> String {
    match raw.rfind('#') {
        Some(index) if raw[index + 1..].chars().all(|c| c.is_ascii_digit()) && index > 0 => {
            raw[..index].to_string()
        }
        _ => raw.to_string(),
    }
}

/// Gabungkan proses per nama, urutkan dari RAM terbesar.
pub fn group_processes(rows: Vec<(String, u64, u64)>) -> Vec<ProcessInfo> {
    let mut grouped: HashMap<String, ProcessInfo> = HashMap::new();

    for (raw_name, ram, cpu) in rows {
        let name = clean_process_name(&raw_name);
        if name.is_empty() || name == "_Total" || name.eq_ignore_ascii_case("Idle") {
            continue;
        }

        let entry = grouped.entry(name.clone()).or_insert(ProcessInfo {
            name,
            count: 0,
            ram_bytes: 0,
            cpu_raw_pct: 0.0,
        });
        entry.count += 1;
        entry.ram_bytes = entry.ram_bytes.saturating_add(ram);
        entry.cpu_raw_pct += cpu as f32;
    }

    let mut list: Vec<ProcessInfo> = grouped.into_values().collect();
    list.sort_by(|a, b| {
        b.ram_bytes
            .cmp(&a.ram_bytes)
            .then_with(|| a.name.cmp(&b.name))
    });
    list.truncate(MAX_PROCESSES);
    list
}

/// Kode `Win32_Battery.BatteryStatus` → (sedang mengisi, tersambung listrik).
pub fn battery_flags(status: u16) -> (bool, bool) {
    let charging = matches!(status, 6..=9);
    let on_ac = matches!(status, 2 | 3 | 6..=9 | 11);
    (charging, on_ac)
}

/// Kelvin (atau sepersepuluh Kelvin) → Celsius; nilai tak masuk akal dibuang.
pub fn kelvin_to_celsius(kelvin: f32) -> Option<f32> {
    let celsius = kelvin - 273.15;
    (celsius.is_finite() && celsius > 0.0 && celsius < 150.0).then_some(celsius)
}

// ------------------------------------------------------------------ pembaca

fn read_perf() -> Option<PerfInfo> {
    let memory: Option<Vec<MemoryRow>> = query(
        CIMV2,
        "SELECT CacheBytes, StandbyCacheNormalPriorityBytes, StandbyCacheReserveBytes, \
         StandbyCacheCoreBytes, ModifiedPageListBytes, FreeAndZeroPageListBytes, \
         PercentCommittedBytesInUse, PagesPersec FROM Win32_PerfFormattedData_PerfOS_Memory",
    );
    let disk: Option<Vec<DiskRow>> = query(
        CIMV2,
        "SELECT PercentDiskTime, CurrentDiskQueueLength \
         FROM Win32_PerfFormattedData_PerfDisk_PhysicalDisk WHERE Name='_Total'",
    );

    if memory.is_none() && disk.is_none() {
        return None;
    }

    let mut info = PerfInfo::default();

    if let Some(row) = memory.and_then(|rows| rows.into_iter().next()) {
        let standby = [
            row.standby_cache_normal_priority_bytes,
            row.standby_cache_reserve_bytes,
            row.standby_cache_core_bytes,
        ]
        .into_iter()
        .flatten()
        .fold(None, |acc: Option<u64>, value| {
            Some(acc.unwrap_or(0).saturating_add(value))
        });

        info.cache_bytes = row.cache_bytes;
        info.standby_bytes = standby;
        info.modified_bytes = row.modified_page_list_bytes;
        info.free_bytes = row.free_and_zero_page_list_bytes;
        info.committed_pct = row.percent_committed_bytes_in_use.map(|v| v as f32);
        info.pages_per_sec = row.pages_persec.map(|v| v as f32);
    }

    if let Some(row) = disk.and_then(|rows| rows.into_iter().next()) {
        info.disk_busy_pct = row.percent_disk_time.map(|v| (v as f32).min(100.0));
        info.disk_queue = row.current_disk_queue_length.map(|v| v as f32);
    }

    Some(info)
}

fn read_processes() -> Vec<ProcessInfo> {
    let rows: Option<Vec<ProcessRow>> = query(
        CIMV2,
        "SELECT Name, WorkingSetPrivate, PercentProcessorTime \
         FROM Win32_PerfFormattedData_PerfProc_Process",
    );

    let Some(rows) = rows else {
        return Vec::new();
    };

    group_processes(
        rows.into_iter()
            .filter_map(|row| {
                Some((
                    row.name?,
                    row.working_set_private.unwrap_or(0),
                    row.percent_processor_time.unwrap_or(0),
                ))
            })
            .collect(),
    )
}

fn read_thermal() -> Option<f32> {
    let rows: Vec<ThermalRow> = query(
        CIMV2,
        "SELECT Temperature, HighPrecisionTemperature \
         FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation",
    )?;

    rows.iter()
        .filter_map(|row| {
            let high_precision = row
                .high_precision_temperature
                .filter(|value| *value > 0)
                .map(|value| value as f32 / 10.0);
            let kelvin = high_precision.or(row.temperature.map(|value| value as f32))?;
            kelvin_to_celsius(kelvin)
        })
        .reduce(f32::max)
}

fn read_battery() -> Option<BatteryLive> {
    let rows: Vec<BatteryRow> = query(
        CIMV2,
        "SELECT EstimatedChargeRemaining, BatteryStatus, EstimatedRunTime FROM Win32_Battery",
    )?;
    let row = rows.into_iter().next()?;

    let (charging, on_ac) = battery_flags(row.battery_status.unwrap_or(0));
    let minutes_left = row
        .estimated_run_time
        .filter(|minutes| *minutes != UNKNOWN_RUNTIME && !on_ac);

    // Laju pengosongan dari ROOT\WMI = daya seluruh laptop. Tanpa admin sering
    // tersedia; bila tidak, nilainya `None` (bukan nol).
    let flow: Option<Vec<BatteryFlowRow>> = query(
        "ROOT\\WMI",
        "SELECT Discharging, DischargeRate FROM BatteryStatus",
    );
    let discharge_w = flow
        .and_then(|rows| rows.into_iter().next())
        .filter(|row| row.discharging.unwrap_or(false))
        .and_then(|row| row.discharge_rate)
        .filter(|rate| *rate > 0)
        .map(|rate| rate as f32 / 1000.0);

    Some(BatteryLive {
        percent: row.estimated_charge_remaining.map(|pct| pct.min(100) as u8),
        charging,
        on_ac,
        minutes_left,
        discharge_w,
    })
}

fn read_utc_offset() -> Option<i32> {
    let rows: Vec<ClockRow> = query(CIMV2, "SELECT CurrentTimeZone FROM Win32_OperatingSystem")?;
    rows.into_iter()
        .next()
        .and_then(|row| row.current_time_zone)
        .map(i32::from)
}

fn run(shared: Arc<Mutex<PerfShared>>) {
    let mut round: u32 = 0;
    let mut battery_retry_at: u32 = 0;

    loop {
        let perf = read_perf();
        let processes = read_processes();
        let thermal = read_thermal();

        // Desktop tidak punya baterai: berhenti bertanya selama ±15 menit.
        let battery = if round >= battery_retry_at {
            let reading = read_battery();
            if reading.is_none() {
                battery_retry_at = round + 225;
            }
            reading
        } else {
            None
        };

        let offset = if round.is_multiple_of(150) {
            read_utc_offset()
        } else {
            None
        };

        if let Ok(mut state) = shared.lock() {
            state.perf = perf;
            state.processes = processes;
            state.thermal_c = thermal;
            state.battery = battery;
            if let Some(minutes) = offset {
                state.utc_offset_min = minutes;
            }
            state.updated_ms = now_ms();
        }

        round = round.wrapping_add(1);
        thread::sleep(PERIOD);
    }
}

// ----------------------------------------------------------------- provider

pub struct PerfWmiProvider {
    shared: Arc<Mutex<PerfShared>>,
}

impl PerfWmiProvider {
    pub fn new() -> Self {
        Self { shared: shared() }
    }
}

impl Default for PerfWmiProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SensorProvider for PerfWmiProvider {
    fn name(&self) -> &'static str {
        "perf_wmi"
    }

    fn read(&mut self) -> SensorResult {
        let state = self
            .shared
            .lock()
            .map_err(|_| SensorError::Unavailable("state kinerja terkunci".into()))?
            .clone();

        // Putaran pertama belum selesai: bukan kegagalan, cukup belum ada data.
        if state.updated_ms == 0 {
            return Ok(PartialMetrics::default());
        }

        if now_ms().saturating_sub(state.updated_ms) > STALE_AFTER_MS {
            return Err(SensorError::Unavailable(
                "pembacaan kinerja WMI berhenti memperbarui".into(),
            ));
        }

        Ok(PartialMetrics {
            perf: state.perf,
            processes: state.processes,
            battery: state.battery,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_duplicate_suffix_only() {
        assert_eq!(clean_process_name("chrome#12"), "chrome");
        assert_eq!(clean_process_name("chrome"), "chrome");
        assert_eq!(clean_process_name("C#Editor"), "C#Editor");
    }

    #[test]
    fn groups_processes_by_name_and_sorts_by_ram() {
        let list = group_processes(vec![
            ("chrome".into(), 300, 10),
            ("chrome#1".into(), 500, 20),
            ("code".into(), 600, 5),
            ("_Total".into(), 9999, 99),
            ("Idle".into(), 1, 1),
        ]);

        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "chrome");
        assert_eq!(list[0].count, 2);
        assert_eq!(list[0].ram_bytes, 800);
        assert!((list[0].cpu_raw_pct - 30.0).abs() < f32::EPSILON);
        assert_eq!(list[1].name, "code");
    }

    #[test]
    fn maps_battery_status_codes() {
        assert_eq!(battery_flags(1), (false, false), "discharging");
        assert_eq!(battery_flags(2), (false, true), "AC, tidak mengisi");
        assert_eq!(battery_flags(6), (true, true), "mengisi");
    }

    #[test]
    fn converts_kelvin_and_rejects_nonsense() {
        assert!((kelvin_to_celsius(323.15).unwrap_or(0.0) - 50.0).abs() < 0.01);
        assert_eq!(kelvin_to_celsius(0.0), None);
        assert_eq!(kelvin_to_celsius(900.0), None);
    }
}
