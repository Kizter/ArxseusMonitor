//! Pemindaian semua penyimpanan + kesehatannya.
//!
//! Sumber, dari yang paling mudah diakses ke yang butuh hak lebih:
//! 1. `MSFT_PhysicalDisk` (status kesehatan Windows, jenis media, bus) — tanpa admin;
//! 2. `Win32_DiskDrive.Status` (`Pred Fail` = SMART memprediksi kerusakan);
//! 3. `MSFT_StorageReliabilityCounter` (suhu, wear, jam hidup) — sering butuh admin;
//! 4. sensor storage dari helper ber-driver (suhu, "Percentage Used") bila berjalan.
//!
//! Bagian yang tidak terbaca ditandai `None`, bukan nol, dan dicatat di `notes`
//! supaya UI bisa menjelaskan kenapa angkanya kosong.

use super::{CIMV2, wmi_rows};
use crate::health::{Direction, Level, classify};
use crate::monitor::model::now_ms;
use crate::sensors::helper::{self, HelperFile};
use serde::{Deserialize, Serialize};

const STORAGE_NS: &str = "ROOT\\Microsoft\\Windows\\Storage";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveHealth {
    pub name: String,
    /// "ssd" | "hdd" | "scm" | "unknown"
    pub media: &'static str,
    /// "nvme" | "sata" | "usb" | "other"
    pub bus: &'static str,
    pub size_bytes: Option<u64>,
    /// "healthy" | "warning" | "unhealthy" | "unknown"
    pub windows_health: &'static str,
    pub predicts_failure: bool,
    pub temp_c: Option<f32>,
    pub life_left_pct: Option<f32>,
    pub power_on_hours: Option<u32>,
    pub level: Level,
    pub reason_key: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeView {
    pub letter: String,
    pub label: Option<String>,
    pub file_system: Option<String>,
    /// "local" | "removable" | "network" | "optical" | "other"
    pub kind: &'static str,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub free_pct: f64,
    pub level: Level,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageScan {
    pub at: u64,
    pub drives: Vec<DriveHealth>,
    pub volumes: Vec<VolumeView>,
    /// Kunci catatan: `reliability_unavailable`, `helper_off`, `no_physical_info`.
    pub notes: Vec<&'static str>,
}

// ------------------------------------------------------------------ baris WMI

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PhysicalDiskRow {
    friendly_name: Option<String>,
    media_type: Option<u16>,
    bus_type: Option<u16>,
    health_status: Option<u16>,
    size: Option<u64>,
    device_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ReliabilityRow {
    device_id: Option<String>,
    temperature: Option<u8>,
    wear: Option<u8>,
    power_on_hours: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DiskDriveRow {
    model: Option<String>,
    size: Option<u64>,
    status: Option<String>,
    interface_type: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LogicalDiskRow {
    #[serde(rename = "DeviceID")]
    device_id: Option<String>,
    volume_name: Option<String>,
    file_system: Option<String>,
    size: Option<u64>,
    free_space: Option<u64>,
    drive_type: Option<u32>,
}

// ------------------------------------------------------------------- logika

pub fn media_name(code: Option<u16>) -> &'static str {
    match code {
        Some(3) => "hdd",
        Some(4) => "ssd",
        Some(5) => "scm",
        _ => "unknown",
    }
}

pub fn bus_name(code: Option<u16>) -> &'static str {
    match code {
        Some(17) => "nvme",
        Some(11) | Some(10) => "sata",
        Some(7) => "usb",
        _ => "other",
    }
}

fn health_name(code: Option<u16>) -> &'static str {
    match code {
        Some(0) => "healthy",
        Some(1) => "warning",
        Some(2) => "unhealthy",
        _ => "unknown",
    }
}

/// Nama dari dua sumber WMI cocok bila sama atau yang satu memuat yang lain.
fn same_model(a: &str, b: &str) -> bool {
    let a = a.trim().to_ascii_lowercase();
    let b = b.trim().to_ascii_lowercase();
    !a.is_empty() && !b.is_empty() && (a == b || a.contains(&b) || b.contains(&a))
}

/// Ambang suhu penyimpanan (°C): (waspada, bahaya).
///
/// Dasar: lembar data produsen umumnya menetapkan suhu operasi maksimum ±60 °C
/// untuk HDD dan ±70 °C (throttle ±80 °C) untuk SSD/NVMe.
pub fn temp_limits(media: &str) -> (f64, f64) {
    if media == "hdd" {
        (50.0, 60.0)
    } else {
        (70.0, 80.0)
    }
}

/// Nilai "sisa umur" dari daftar level helper. LHM menamai sensor ini berbeda
/// antar model: "Percentage Used"/"Wear" (terpakai) atau "Remaining Life" (sisa).
pub fn life_left_from_levels(levels: &[(String, f32)]) -> Option<f32> {
    for (name, value) in levels {
        let name = name.to_ascii_lowercase();
        if name.contains("percentage used") || name.contains("wear") {
            return Some((100.0 - value).clamp(0.0, 100.0));
        }
        if name.contains("remaining life") || name.contains("life remaining") || name == "life" {
            return Some(value.clamp(0.0, 100.0));
        }
    }
    None
}

/// Putuskan level + kunci alasan sebuah drive. Murni (tanpa I/O) agar bisa diuji.
pub fn judge(
    media: &str,
    windows_health: &str,
    predicts_failure: bool,
    temp_c: Option<f32>,
    life_left_pct: Option<f32>,
) -> (Level, &'static str) {
    if predicts_failure {
        return (Level::Danger, "storage.pred_fail");
    }
    if windows_health == "unhealthy" {
        return (Level::Danger, "storage.unhealthy");
    }
    if let Some(life) = life_left_pct
        && life < 10.0
    {
        return (Level::Danger, "storage.life_critical");
    }

    let (warn, danger) = temp_limits(media);
    let temp_level = classify(
        temp_c.map(f64::from),
        warn,
        danger,
        Direction::HigherIsWorse,
    );
    if temp_level == Level::Danger {
        return (Level::Danger, "storage.very_hot");
    }

    if windows_health == "warning" {
        return (Level::Warn, "storage.warning");
    }
    if let Some(life) = life_left_pct
        && life < 30.0
    {
        return (Level::Warn, "storage.life_low");
    }
    if temp_level == Level::Warn {
        return (Level::Warn, "storage.hot");
    }

    // Tidak ada tanda masalah. "Aman" hanya bila setidaknya ada satu sinyal
    // sehat yang benar-benar terbaca; kalau tidak, jujur: tidak diketahui.
    if windows_health == "healthy" || temp_c.is_some() || life_left_pct.is_some() {
        (Level::Safe, "storage.ok")
    } else {
        (Level::Unknown, "storage.unknown")
    }
}

fn volume_kind(code: Option<u32>) -> &'static str {
    match code {
        Some(2) => "removable",
        Some(3) => "local",
        Some(4) => "network",
        Some(5) => "optical",
        _ => "other",
    }
}

fn find_helper_sensors<'a>(
    file: Option<&'a HelperFile>,
    name: &str,
) -> Option<&'a helper::HelperStorage> {
    file?
        .storage
        .iter()
        .find(|item| same_model(&item.name, name))
}

/// Pindai semua penyimpanan. Blocking; panggil dari `spawn_blocking`.
pub fn scan() -> StorageScan {
    let mut notes: Vec<&'static str> = Vec::new();

    let physical = wmi_rows::<PhysicalDiskRow>(STORAGE_NS, "SELECT * FROM MSFT_PhysicalDisk").ok();
    let drives_win32 =
        wmi_rows::<DiskDriveRow>(CIMV2, "SELECT * FROM Win32_DiskDrive").unwrap_or_default();
    let reliability =
        wmi_rows::<ReliabilityRow>(STORAGE_NS, "SELECT * FROM MSFT_StorageReliabilityCounter").ok();

    if reliability.as_ref().is_none_or(|rows| rows.is_empty()) {
        notes.push("reliability_unavailable");
    }

    // Data helper dipakai bila segar; kalau tidak, catat "helper_off".
    let helper_file = helper::read_file(&helper::default_out_path())
        .ok()
        .filter(|file| helper::is_fresh(file, now_ms()));
    if helper_file.is_none() {
        notes.push("helper_off");
    }

    let mut drives: Vec<DriveHealth> = Vec::new();

    match physical {
        Some(rows) if !rows.is_empty() => {
            for row in rows {
                let name = row
                    .friendly_name
                    .clone()
                    .unwrap_or_else(|| "Drive".to_string())
                    .trim()
                    .to_string();
                let media = media_name(row.media_type);
                let windows_health = health_name(row.health_status);

                let win32 = drives_win32
                    .iter()
                    .find(|drive| drive.model.as_deref().is_some_and(|m| same_model(m, &name)));
                let predicts_failure = win32
                    .and_then(|drive| drive.status.as_deref())
                    .is_some_and(|status| status.eq_ignore_ascii_case("Pred Fail"));

                let counters = reliability.as_ref().and_then(|rows| {
                    rows.iter().find(|counter| {
                        counter.device_id.is_some() && counter.device_id == row.device_id
                    })
                });
                let sensors = find_helper_sensors(helper_file.as_ref(), &name);

                let temp_c = counters
                    .and_then(|c| c.temperature)
                    .filter(|t| *t > 0)
                    .map(f32::from)
                    .or_else(|| sensors.and_then(|s| s.temp_c));
                let life_left = counters
                    .and_then(|c| c.wear)
                    .map(|used| (100.0 - f32::from(used)).clamp(0.0, 100.0))
                    .or_else(|| {
                        sensors.and_then(|s| {
                            let levels: Vec<(String, f32)> = s
                                .levels
                                .iter()
                                .map(|level| (level.name.clone(), level.value))
                                .collect();
                            life_left_from_levels(&levels)
                        })
                    });

                let (level, reason_key) =
                    judge(media, windows_health, predicts_failure, temp_c, life_left);

                drives.push(DriveHealth {
                    name,
                    media,
                    bus: bus_name(row.bus_type),
                    size_bytes: row.size,
                    windows_health,
                    predicts_failure,
                    temp_c,
                    life_left_pct: life_left,
                    power_on_hours: counters.and_then(|c| c.power_on_hours),
                    level,
                    reason_key,
                });
            }
        }
        _ => {
            // Fallback: hanya Win32_DiskDrive (tanpa jenis media / status Windows).
            notes.push("no_physical_info");
            for drive in &drives_win32 {
                let predicts_failure = drive
                    .status
                    .as_deref()
                    .is_some_and(|status| status.eq_ignore_ascii_case("Pred Fail"));
                let name = drive.model.clone().unwrap_or_else(|| "Drive".to_string());
                let bus = match drive.interface_type.as_deref() {
                    Some(kind) if kind.eq_ignore_ascii_case("USB") => "usb",
                    Some(kind) if kind.eq_ignore_ascii_case("IDE") => "sata",
                    _ => "other",
                };
                let sensors = find_helper_sensors(helper_file.as_ref(), &name);
                let temp_c = sensors.and_then(|s| s.temp_c);
                let (level, reason_key) =
                    judge("unknown", "unknown", predicts_failure, temp_c, None);

                drives.push(DriveHealth {
                    name,
                    media: "unknown",
                    bus,
                    size_bytes: drive.size,
                    windows_health: "unknown",
                    predicts_failure,
                    temp_c,
                    life_left_pct: None,
                    power_on_hours: None,
                    level,
                    reason_key,
                });
            }
        }
    }

    let volumes = wmi_rows::<LogicalDiskRow>(CIMV2, "SELECT * FROM Win32_LogicalDisk")
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| {
            let total = row.size.filter(|size| *size > 0)?;
            let free = row.free_space.unwrap_or(0).min(total);
            let free_pct = (free as f64 / total as f64 * 1000.0).round() / 10.0;

            Some(VolumeView {
                letter: row.device_id?,
                label: row.volume_name.filter(|label| !label.trim().is_empty()),
                file_system: row.file_system,
                kind: volume_kind(row.drive_type),
                total_bytes: total,
                free_bytes: free,
                free_pct,
                level: classify(Some(free_pct), 15.0, 8.0, Direction::LowerIsWorse),
            })
        })
        .collect();

    StorageScan {
        at: now_ms(),
        drives,
        volumes,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predicted_failure_is_always_danger() {
        let (level, key) = judge("ssd", "healthy", true, Some(30.0), Some(99.0));
        assert_eq!(level, Level::Danger);
        assert_eq!(key, "storage.pred_fail");
    }

    #[test]
    fn low_life_warns_then_turns_critical() {
        assert_eq!(
            judge("ssd", "healthy", false, None, Some(25.0)).1,
            "storage.life_low"
        );
        assert_eq!(
            judge("ssd", "healthy", false, None, Some(5.0)).1,
            "storage.life_critical"
        );
    }

    #[test]
    fn hdd_runs_hotter_limits_than_ssd_do_not() {
        // 55 °C: waspada untuk HDD, wajar untuk SSD.
        assert_eq!(
            judge("hdd", "healthy", false, Some(55.0), None).0,
            Level::Warn
        );
        assert_eq!(
            judge("ssd", "healthy", false, Some(55.0), None).0,
            Level::Safe
        );
    }

    #[test]
    fn nothing_readable_is_unknown_not_safe() {
        let (level, key) = judge("unknown", "unknown", false, None, None);
        assert_eq!(level, Level::Unknown);
        assert_eq!(key, "storage.unknown");
    }

    #[test]
    fn reads_life_from_helper_levels() {
        let used = vec![("Percentage Used".to_string(), 12.0)];
        assert_eq!(life_left_from_levels(&used), Some(88.0));
        let left = vec![("Remaining Life".to_string(), 64.0)];
        assert_eq!(life_left_from_levels(&left), Some(64.0));
        assert_eq!(life_left_from_levels(&[]), None);
    }

    #[test]
    fn model_names_match_loosely() {
        assert!(same_model("Samsung SSD 980 1TB", "samsung ssd 980 1tb "));
        assert!(same_model(
            "WDC WD10EZEX",
            "WDC WD10EZEX-08WN4A0 ATA Device"
        ));
        assert!(!same_model("", "x"));
    }
}
