//! Kesehatan baterai: kapasitas penuh sekarang dibanding kapasitas desain.
//!
//! Sumber: `ROOT\WMI` (`BatteryStaticData`, `BatteryFullChargedCapacity`,
//! `BatteryCycleCount`) — tanpa admin di sebagian besar laptop. Kesehatan =
//! `FullChargedCapacity / DesignedCapacity`. Bila laptop tidak mengekspos
//! kapasitas, hasilnya `unknown` (bukan 100%).

use super::{wmi_rows, CIMV2};
use crate::health::Level;
use crate::monitor::model::now_ms;
use serde::{Deserialize, Serialize};

const WMI_NS: &str = "ROOT\\WMI";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryHealth {
    pub at: u64,
    /// Ada baterai di perangkat ini? `false` = desktop (bukan galat).
    pub present: bool,
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub design_mwh: Option<u32>,
    pub full_mwh: Option<u32>,
    pub health_pct: Option<f64>,
    pub cycle_count: Option<u32>,
    pub level: Level,
    pub reason_key: &'static str,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PresenceRow {
    #[serde(rename = "DeviceID")]
    device_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StaticRow {
    designed_capacity: Option<u32>,
    manufacture_name: Option<String>,
    device_name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FullRow {
    full_charged_capacity: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CycleRow {
    cycle_count: Option<u32>,
}

/// Persentase kesehatan; `None` bila data tidak masuk akal.
pub fn health_percent(design: Option<u32>, full: Option<u32>) -> Option<f64> {
    let design = design.filter(|value| *value > 0)?;
    let full = full.filter(|value| *value > 0)?;
    let pct = f64::from(full) / f64::from(design) * 100.0;
    // Pembacaan > 120% menandakan firmware melaporkan kapasitas desain salah.
    (pct <= 120.0).then(|| (pct.min(100.0) * 10.0).round() / 10.0)
}

/// Ambang: ≥ 80% baik, 60–80% mulai aus, < 60% lemah. 80% adalah batas yang
/// dipakai umum oleh produsen laptop dan Apple untuk "layak diganti".
pub fn judge(health_pct: Option<f64>) -> (Level, &'static str) {
    match health_pct {
        None => (Level::Unknown, "battery.unknown"),
        Some(pct) if pct >= 80.0 => (Level::Safe, "battery.ok"),
        Some(pct) if pct >= 60.0 => (Level::Warn, "battery.worn"),
        Some(_) => (Level::Danger, "battery.weak"),
    }
}

/// Baca kesehatan baterai. Blocking; panggil dari `spawn_blocking`.
pub fn read() -> BatteryHealth {
    let present = wmi_rows::<PresenceRow>(CIMV2, "SELECT DeviceID FROM Win32_Battery")
        .map(|rows| !rows.is_empty())
        .unwrap_or(false);

    if !present {
        return BatteryHealth {
            at: now_ms(),
            present: false,
            name: None,
            manufacturer: None,
            design_mwh: None,
            full_mwh: None,
            health_pct: None,
            cycle_count: None,
            level: Level::Unknown,
            reason_key: "battery.none",
        };
    }

    let static_row = wmi_rows::<StaticRow>(WMI_NS, "SELECT * FROM BatteryStaticData")
        .ok()
        .and_then(|rows| rows.into_iter().next());
    let full = wmi_rows::<FullRow>(WMI_NS, "SELECT * FROM BatteryFullChargedCapacity")
        .ok()
        .and_then(|rows| rows.into_iter().next())
        .and_then(|row| row.full_charged_capacity);
    let cycles = wmi_rows::<CycleRow>(WMI_NS, "SELECT * FROM BatteryCycleCount")
        .ok()
        .and_then(|rows| rows.into_iter().next())
        .and_then(|row| row.cycle_count)
        .filter(|count| *count > 0);

    let design = static_row.as_ref().and_then(|row| row.designed_capacity);
    let health_pct = health_percent(design, full);
    let (level, reason_key) = judge(health_pct);

    BatteryHealth {
        at: now_ms(),
        present: true,
        name: static_row
            .as_ref()
            .and_then(|row| row.device_name.clone())
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty()),
        manufacturer: static_row
            .as_ref()
            .and_then(|row| row.manufacture_name.clone())
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty()),
        design_mwh: design,
        full_mwh: full,
        health_pct,
        cycle_count: cycles,
        level,
        reason_key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_health_from_capacities() {
        assert_eq!(health_percent(Some(50_000), Some(40_000)), Some(80.0));
        assert_eq!(health_percent(Some(50_000), Some(50_500)), Some(100.0));
    }

    #[test]
    fn rejects_missing_or_absurd_capacities() {
        assert_eq!(health_percent(None, Some(1)), None);
        assert_eq!(health_percent(Some(0), Some(1)), None);
        assert_eq!(health_percent(Some(1000), Some(5000)), None, "500% = data salah");
    }

    #[test]
    fn judges_by_threshold() {
        assert_eq!(judge(Some(92.0)).0, Level::Safe);
        assert_eq!(judge(Some(79.9)).0, Level::Warn);
        assert_eq!(judge(Some(55.0)).0, Level::Danger);
        assert_eq!(judge(None).0, Level::Unknown);
    }
}
