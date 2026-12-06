//! Pelacak konsumsi daya dan biaya listrik.
//!
//! Daya (W) dari `Snapshot.power.total_w` diintegrasikan terhadap waktu menjadi
//! kWh per hari. Disimpan di satu berkas JSON kecil (`energy.json`, sama seperti
//! settings — bukan database, D34) dan dipangkas ke 400 hari terakhir.
//!
//! Batasan yang harus tertulis jujur di UI: hanya waktu **saat aplikasi berjalan**
//! yang terhitung, dan angkanya perkiraan kecuali `coverage == "full"`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;

/// Celah sampel yang dianggap sleep/resume; tidak diintegrasikan.
const MAX_GAP_MS: u64 = 10_000;
const SAVE_EVERY_MS: u64 = 60_000;
const KEEP_DAYS: i64 = 400;

#[derive(Debug, Default, Serialize, Deserialize)]
struct EnergyFile {
    /// Nomor hari lokal (hari sejak 1970-01-01) → kWh.
    days: BTreeMap<i64, f64>,
}

pub struct EnergyTracker {
    path: PathBuf,
    days: BTreeMap<i64, f64>,
    last_at: Option<u64>,
    last_watts: Option<f64>,
    /// kWh sejak aplikasi dijalankan.
    session_kwh: f64,
    session_seconds: f64,
    dirty: bool,
    last_saved_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayKwh {
    /// `YYYY-MM-DD`
    pub date: String,
    pub kwh: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyReport {
    pub current_w: Option<f64>,
    pub today_kwh: f64,
    pub week_kwh: f64,
    pub month_kwh: f64,
    pub session_kwh: f64,
    pub session_avg_w: Option<f64>,
    pub today_cost: f64,
    pub week_cost: f64,
    pub month_cost: f64,
    /// Proyeksi sebulan penuh dari rata-rata harian bulan berjalan.
    pub projected_month_kwh: Option<f64>,
    pub projected_month_cost: Option<f64>,
    pub tariff_per_kwh: f64,
    pub currency: String,
    pub daily: Vec<DayKwh>,
}

// ------------------------------------------------------------- kalender

/// Hari sejak epoch → (tahun, bulan, tanggal). Algoritma Howard Hinnant,
/// dipakai supaya tidak perlu crate `chrono` hanya untuk tanggal lokal.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = (y - era * 400) as u64;
    let m = u64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + u64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Nomor hari lokal dari milidetik UTC dan selisih zona waktu (menit).
pub fn local_day(at_ms: u64, utc_offset_min: i32) -> i64 {
    let seconds = (at_ms / 1000) as i64 + i64::from(utc_offset_min) * 60;
    seconds.div_euclid(86_400)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    (days_from_civil(next_year, next_month, 1) - days_from_civil(year, month, 1)) as u32
}

fn date_string(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

impl EnergyTracker {
    pub fn new(path: PathBuf) -> Self {
        let days = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<EnergyFile>(&text).ok())
            .map(|file| file.days)
            .unwrap_or_default();

        Self {
            path,
            days,
            last_at: None,
            last_watts: None,
            session_kwh: 0.0,
            session_seconds: 0.0,
            dirty: false,
            last_saved_at: 0,
        }
    }

    /// Catat satu sampel. `watts == None` (daya tak terukur) tidak menambah apa
    /// pun, tetapi tetap memajukan jam supaya celah tidak "dilunasi" nanti.
    pub fn add(&mut self, at_ms: u64, watts: Option<f64>, utc_offset_min: i32) {
        let previous = self.last_at.replace(at_ms);
        let previous_watts = std::mem::replace(&mut self.last_watts, watts);

        if let (Some(previous), Some(watts)) = (previous, previous_watts) {
            let gap = at_ms.saturating_sub(previous);
            // Trapesium sederhana memakai daya sampel sebelumnya untuk interval ini.
            if gap > 0 && gap <= MAX_GAP_MS && watts.is_finite() && watts >= 0.0 {
                let seconds = gap as f64 / 1000.0;
                let kwh = watts * seconds / 3_600_000.0;
                *self
                    .days
                    .entry(local_day(at_ms, utc_offset_min))
                    .or_insert(0.0) += kwh;
                self.session_kwh += kwh;
                self.session_seconds += seconds;
                self.dirty = true;
            }
        }

        if self.dirty && at_ms.saturating_sub(self.last_saved_at) >= SAVE_EVERY_MS {
            let _ = self.flush(at_ms, utc_offset_min);
        }
    }

    /// Tulis ke disk. Dipanggil berkala dan saat aplikasi keluar.
    pub fn flush(&mut self, at_ms: u64, utc_offset_min: i32) -> io::Result<()> {
        let today = local_day(at_ms, utc_offset_min);
        self.days.retain(|day, _| *day >= today - KEEP_DAYS);

        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string(&EnergyFile {
            days: self.days.clone(),
        })
        .map_err(io::Error::other)?;
        fs::write(&self.path, text)?;

        self.dirty = false;
        self.last_saved_at = at_ms;
        Ok(())
    }

    pub fn report(
        &self,
        now_ms: u64,
        utc_offset_min: i32,
        current_w: Option<f64>,
        tariff: f64,
        currency: &str,
    ) -> EnergyReport {
        let today = local_day(now_ms, utc_offset_min);
        let sum =
            |from: i64, to: i64| -> f64 { self.days.range(from..=to).map(|(_, kwh)| *kwh).sum() };

        let (year, month, day_of_month) = civil_from_days(today);
        let month_start = today - i64::from(day_of_month) + 1;

        let today_kwh = sum(today, today);
        let week_kwh = sum(today - 6, today);
        let month_kwh = sum(month_start, today);

        let days_with_data = self
            .days
            .range(month_start..=today)
            .filter(|(_, kwh)| **kwh > 0.0)
            .count();
        let projected = (days_with_data > 0)
            .then(|| month_kwh / days_with_data as f64 * f64::from(days_in_month(year, month)));

        let daily = (0..14)
            .rev()
            .map(|offset| {
                let day = today - offset;
                DayKwh {
                    date: date_string(day),
                    kwh: round3(self.days.get(&day).copied().unwrap_or(0.0)),
                }
            })
            .collect();

        EnergyReport {
            current_w,
            today_kwh: round3(today_kwh),
            week_kwh: round3(week_kwh),
            month_kwh: round3(month_kwh),
            session_kwh: round3(self.session_kwh),
            session_avg_w: (self.session_seconds > 5.0)
                .then(|| self.session_kwh * 3_600_000.0 / self.session_seconds)
                .map(|watts| (watts * 10.0).round() / 10.0),
            today_cost: (today_kwh * tariff).round(),
            week_cost: (week_kwh * tariff).round(),
            month_cost: (month_kwh * tariff).round(),
            projected_month_kwh: projected.map(round3),
            projected_month_cost: projected.map(|kwh| (kwh * tariff).round()),
            tariff_per_kwh: tariff,
            currency: currency.to_string(),
            daily,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker() -> EnergyTracker {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "arxseus-energy-test-{}-{id}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        EnergyTracker::new(path)
    }

    #[test]
    fn calendar_roundtrip() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(days_from_civil(2026, 12, 2)), (2026, 12, 2));
        assert_eq!(days_in_month(2028, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2026, 12), 31);
    }

    #[test]
    fn local_day_respects_offset() {
        // 2026-12-01 20:00 UTC adalah 2026-12-02 03:00 di UTC+7.
        let utc = days_from_civil(2026, 12, 1) as u64 * 86_400_000 + 20 * 3_600_000;
        assert_eq!(local_day(utc, 0), days_from_civil(2026, 12, 1));
        assert_eq!(local_day(utc, 420), days_from_civil(2026, 12, 2));
    }

    #[test]
    fn integrates_constant_power() {
        let mut energy = tracker();
        let start = days_from_civil(2026, 12, 2) as u64 * 86_400_000 + 12 * 3_600_000;
        // 100 W selama 1 jam (360 sampel × 10 detik) = 0,1 kWh.
        for step in 0..=360u64 {
            energy.add(start + step * 10_000, Some(100.0), 0);
        }
        let report = energy.report(start + 3_600_000, 0, Some(100.0), 1000.0, "IDR");
        assert!(
            (report.today_kwh - 0.1).abs() < 0.002,
            "today = {}",
            report.today_kwh
        );
        assert_eq!(report.today_cost, 100.0, "0,1 kWh × 1000");
    }

    #[test]
    fn long_gap_is_not_integrated() {
        let mut energy = tracker();
        let start = days_from_civil(2026, 12, 2) as u64 * 86_400_000;
        energy.add(start, Some(200.0), 0);
        energy.add(start + 3_600_000, Some(200.0), 0); // 1 jam kemudian = tidur
        assert_eq!(energy.session_kwh, 0.0);
    }

    #[test]
    fn unmeasured_power_adds_nothing() {
        let mut energy = tracker();
        let start = days_from_civil(2026, 12, 2) as u64 * 86_400_000;
        energy.add(start, None, 0);
        energy.add(start + 2000, None, 0);
        assert_eq!(energy.session_kwh, 0.0);
    }

    #[test]
    fn persists_and_reloads() {
        let mut energy = tracker();
        let start = days_from_civil(2026, 12, 2) as u64 * 86_400_000;
        // 4 sampel × 10 s pada 1000 W = 0,008 kWh; cukup besar untuk lolos
        // pembulatan tiga desimal di laporan.
        for step in 0..4u64 {
            energy.add(start + step * 10_000, Some(1000.0), 0);
        }
        energy.flush(start + 30_000, 0).expect("tulis");

        let reloaded = EnergyTracker::new(energy.path.clone());
        let report = reloaded.report(start + 30_000, 0, None, 1000.0, "IDR");
        assert!(
            (report.today_kwh - 0.008).abs() < 0.001,
            "today = {}",
            report.today_kwh
        );
        let _ = fs::remove_file(&energy.path);
    }
}
