//! Gaming Session Replay: merekam performa selama bermain, lalu menganalisisnya.
//!
//! Sesi dimulai manual (tombol) atau otomatis saat helper melaporkan FPS ≥ 20 dari
//! satu proses selama 10 detik; berhenti manual atau setelah 30 detik tanpa FPS.
//! Setiap tick poller menambah satu sampel di memori; saat sesi selesai ia ditulis
//! sebagai satu berkas JSON di `%APPDATA%\ArxseusMonitor\sessions\` (D35) — bukan
//! database, dan tidak ada yang direkam di luar sesi.
//!
//! Tanpa helper, sesi manual tetap merekam beban/suhu/RAM tetapi FPS kosong dan
//! UI menyatakannya terang-terangan (tidak ada FPS karangan).

use crate::analysis::Finding;
use crate::health::Level;
use crate::monitor::model::{SessionStatus, Snapshot};
use crate::sensors::FpsSecond;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const AUTO_START_FPS: f32 = 20.0;
const AUTO_START_AFTER_MS: u64 = 10_000;
const AUTO_STOP_AFTER_MS: u64 = 30_000;
const MIN_KEEP_SECS: u64 = 20;
const MAX_SAMPLES: usize = 20_000;

/// Proses yang sering memunculkan FPS tinggi tetapi bukan game.
const IGNORED: &[&str] = &[
    "chrome",
    "msedge",
    "firefox",
    "brave",
    "opera",
    "vivaldi",
    "vlc",
    "mpc-hc",
    "explorer",
    "dwm",
    "teams",
    "discord",
    "spotify",
    "obs64",
    "obs32",
    "code",
    "arxseus-monitor",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSample {
    /// Detik sejak sesi mulai.
    pub t: u32,
    pub fps: Option<f32>,
    pub p99_ms: Option<f32>,
    pub cpu: Option<f32>,
    pub max_core: Option<f32>,
    pub gpu: Option<f32>,
    pub ram: Option<f32>,
    pub vram: Option<f32>,
    pub cpu_temp: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub cpu_w: Option<f32>,
    pub gpu_w: Option<f32>,
    pub total_w: Option<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionSummary {
    pub duration_secs: u64,
    pub avg_fps: Option<f64>,
    pub min_fps: Option<f64>,
    pub max_fps: Option<f64>,
    /// Perkiraan "1% low": 1000 / persentil ke-99 dari p99 frame-time per detik.
    pub low1_fps: Option<f64>,
    pub stutter_count: u32,
    pub avg_cpu: Option<f64>,
    pub avg_gpu: Option<f64>,
    pub max_cpu_temp: Option<f64>,
    pub max_gpu_temp: Option<f64>,
    pub peak_ram_pct: Option<f64>,
    pub avg_watts: Option<f64>,
    pub energy_wh: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionFile {
    pub id: String,
    pub started_at: u64,
    pub ended_at: u64,
    pub game: Option<String>,
    pub auto: bool,
    pub has_fps: bool,
    pub summary: SessionSummary,
    pub insights: Vec<Finding>,
    pub samples: Vec<SessionSample>,
}

/// Kepala berkas saja (tanpa `samples`) untuk daftar sesi.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionHeader {
    pub id: String,
    pub started_at: u64,
    pub ended_at: u64,
    pub game: Option<String>,
    pub auto: bool,
    pub has_fps: bool,
    pub summary: SessionSummary,
}

struct Active {
    id: String,
    started_at: u64,
    game: Option<String>,
    auto: bool,
    samples: Vec<SessionSample>,
    /// (bobot, p99_ms) per detik untuk perkiraan 1% low.
    p99_weights: Vec<(f32, f32)>,
    last_at: u64,
    watt_seconds: f64,
    watt_time: f64,
    quiet_since: Option<u64>,
}

pub struct SessionRecorder {
    dir: PathBuf,
    active: Option<Active>,
    candidate: Option<(u64, String)>,
}

fn ignored(process: &str) -> bool {
    let name = process.to_ascii_lowercase();
    let name = name.trim_end_matches(".exe");
    IGNORED.contains(&name)
}

fn f32o(value: Option<f64>) -> Option<f32> {
    value.map(|v| v as f32)
}

/// Id berkas hanya boleh angka (milidetik epoch): mencegah path traversal.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.chars().all(|c| c.is_ascii_digit())
}

fn mean(values: impl Iterator<Item = f32>) -> Option<f64> {
    let (sum, count) = values.fold((0.0_f64, 0_u32), |(s, c), v| (s + f64::from(v), c + 1));
    (count > 0).then(|| sum / f64::from(count))
}

fn max_of(values: impl Iterator<Item = f32>) -> Option<f64> {
    values.reduce(f32::max).map(f64::from)
}

fn r1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// Persentil terbobot ke-`p` (0–1) dari pasangan (bobot, nilai).
pub fn weighted_percentile(pairs: &[(f32, f32)], p: f64) -> Option<f32> {
    let total: f64 = pairs.iter().map(|(w, _)| f64::from(*w)).sum();
    if pairs.is_empty() || total <= 0.0 {
        return None;
    }
    let mut sorted: Vec<(f32, f32)> = pairs.to_vec();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));

    let target = total * p;
    let mut acc = 0.0;
    for (weight, value) in &sorted {
        acc += f64::from(*weight);
        if acc >= target {
            return Some(*value);
        }
    }
    sorted.last().map(|(_, v)| *v)
}

/// Buang tiap sampel genap agar sesi panjang tetap berukuran wajar.
fn downsample(samples: &mut Vec<SessionSample>) {
    let mut index = 0;
    samples.retain(|_| {
        index += 1;
        index % 2 == 1
    });
}

impl SessionRecorder {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            active: None,
            candidate: None,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn status(&self, now: u64) -> SessionStatus {
        match &self.active {
            Some(active) => SessionStatus {
                recording: true,
                elapsed_secs: now.saturating_sub(active.started_at) / 1000,
                game: active.game.clone(),
                auto: active.auto,
            },
            None => SessionStatus::default(),
        }
    }

    pub fn is_recording(&self) -> bool {
        self.active.is_some()
    }

    /// Mulai manual. `false` bila sudah ada sesi berjalan.
    pub fn start(&mut self, now: u64, game: Option<String>, auto: bool) -> bool {
        if self.active.is_some() {
            return false;
        }
        self.candidate = None;
        self.active = Some(Active {
            id: now.to_string(),
            started_at: now,
            game,
            auto,
            samples: Vec::new(),
            p99_weights: Vec::new(),
            last_at: now,
            watt_seconds: 0.0,
            watt_time: 0.0,
            quiet_since: None,
        });
        true
    }

    /// Hentikan sesi. Sesi yang terlalu pendek dibuang (mis. salah tekan).
    pub fn stop(&mut self, now: u64) -> Option<SessionFile> {
        let active = self.active.take()?;
        self.candidate = None;

        let duration = now.saturating_sub(active.started_at) / 1000;
        if duration < MIN_KEEP_SECS || active.samples.is_empty() {
            return None;
        }

        let file = finish(active, now);
        if let Err(error) = save(&self.dir, &file) {
            eprintln!("[session] gagal menyimpan sesi: {error}");
        }
        Some(file)
    }

    /// Dipanggil tiap tick poller. Mengembalikan sesi yang baru selesai
    /// otomatis (bila ada).
    pub fn on_tick(
        &mut self,
        snapshot: &Snapshot,
        fps_seconds: &[FpsSecond],
        auto_enabled: bool,
    ) -> Option<SessionFile> {
        let now = snapshot.at;
        let fps_now = snapshot.fps.as_ref();

        // Deteksi otomatis awal sesi.
        if self.active.is_none() && auto_enabled {
            match fps_now {
                Some(fps) if fps.fps as f32 >= AUTO_START_FPS && !ignored(&fps.process) => {
                    let same =
                        matches!(&self.candidate, Some((_, process)) if process == &fps.process);
                    if same {
                        let since = self.candidate.as_ref().map_or(now, |(since, _)| *since);
                        if now.saturating_sub(since) >= AUTO_START_AFTER_MS {
                            self.start(now, Some(fps.process.clone()), true);
                        }
                    } else {
                        self.candidate = Some((now, fps.process.clone()));
                    }
                }
                _ => self.candidate = None,
            }
        }

        let mut auto_finished = false;

        if let Some(active) = self.active.as_mut() {
            let dt = now.saturating_sub(active.last_at);
            active.last_at = now;

            if let Some(watts) = snapshot.power.total_w
                && dt > 0
                && dt <= 10_000
            {
                active.watt_seconds += watts * dt as f64 / 1000.0;
                active.watt_time += dt as f64 / 1000.0;
            }

            for second in fps_seconds {
                if second.frames > 0 {
                    active
                        .p99_weights
                        .push((second.frames as f32, second.p99_ms));
                }
            }
            // Game terdeteksi dari proses FPS pertama yang terlihat (sesi manual).
            if active.game.is_none()
                && let Some(fps) = fps_now
            {
                active.game = Some(fps.process.clone());
            }

            let p99 = fps_seconds
                .iter()
                .map(|s| s.p99_ms)
                .reduce(f32::max)
                .or_else(|| fps_now.map(|f| f.frame_ms_p99 as f32));

            active.samples.push(SessionSample {
                t: (now.saturating_sub(active.started_at) / 1000) as u32,
                fps: fps_now.map(|f| f.fps as f32),
                p99_ms: p99.filter(|_| fps_now.is_some()),
                cpu: f32o(snapshot.metrics.cpu.value),
                max_core: f32o(snapshot.cpu.max_core_pct),
                gpu: f32o(snapshot.gpu.load_pct),
                ram: f32o(snapshot.metrics.ram.value),
                vram: f32o(snapshot.gpu.vram_pct),
                cpu_temp: f32o(snapshot.metrics.cpu_temp.value),
                gpu_temp: f32o(snapshot.metrics.gpu_temp.value),
                cpu_w: f32o(snapshot.power.cpu_w),
                gpu_w: f32o(snapshot.power.gpu_w),
                total_w: f32o(snapshot.power.total_w),
            });
            if active.samples.len() > MAX_SAMPLES {
                downsample(&mut active.samples);
            }

            // Henti otomatis hanya untuk sesi yang dimulai otomatis.
            if active.auto {
                let playing = fps_now.is_some_and(|f| f.fps >= 5.0);
                if playing {
                    active.quiet_since = None;
                } else {
                    let since = *active.quiet_since.get_or_insert(now);
                    if now.saturating_sub(since) >= AUTO_STOP_AFTER_MS {
                        auto_finished = true;
                    }
                }
            }
        }

        if auto_finished {
            // Waktu berakhir = awal masa hening, bukan 30 detik menu kosong.
            let end = self
                .active
                .as_ref()
                .and_then(|a| a.quiet_since)
                .unwrap_or(now);
            return self.stop(end);
        }
        None
    }
}

// --------------------------------------------------------------- ringkasan

fn finish(active: Active, ended_at: u64) -> SessionFile {
    let has_fps = active.samples.iter().any(|s| s.fps.is_some());
    let samples = active.samples;

    let fps_values: Vec<f32> = samples.iter().filter_map(|s| s.fps).collect();
    let avg_fps = mean(fps_values.iter().copied());
    let low1_fps = weighted_percentile(&active.p99_weights, 0.99)
        .filter(|ms| *ms > 0.0)
        .map(|ms| f64::from(1000.0 / ms));

    // Stutter: p99 frame-time melonjak > 2,5× rata-rata (dan > 50 ms).
    let stutter_count = samples
        .iter()
        .filter(|s| match (s.fps, s.p99_ms) {
            (Some(fps), Some(p99)) if fps > 0.0 => p99 > (2.5 * 1000.0 / fps).max(50.0),
            _ => false,
        })
        .count() as u32;

    let energy_wh = (active.watt_time > 0.0).then(|| active.watt_seconds / 3600.0);
    let avg_watts = (active.watt_time > 0.0).then(|| active.watt_seconds / active.watt_time);

    let summary = SessionSummary {
        duration_secs: ended_at.saturating_sub(active.started_at) / 1000,
        avg_fps: avg_fps.map(r1),
        min_fps: fps_values
            .iter()
            .copied()
            .reduce(f32::min)
            .map(|v| r1(f64::from(v))),
        max_fps: fps_values
            .iter()
            .copied()
            .reduce(f32::max)
            .map(|v| r1(f64::from(v))),
        low1_fps: low1_fps.map(r1),
        stutter_count,
        avg_cpu: mean(samples.iter().filter_map(|s| s.cpu)).map(r1),
        avg_gpu: mean(samples.iter().filter_map(|s| s.gpu)).map(r1),
        max_cpu_temp: max_of(samples.iter().filter_map(|s| s.cpu_temp)).map(r1),
        max_gpu_temp: max_of(samples.iter().filter_map(|s| s.gpu_temp)).map(r1),
        peak_ram_pct: max_of(samples.iter().filter_map(|s| s.ram)).map(r1),
        avg_watts: avg_watts.map(r1),
        energy_wh: energy_wh.map(|wh| (wh * 100.0).round() / 100.0),
    };

    let insights = insights(&samples, &summary, has_fps);

    SessionFile {
        id: active.id,
        started_at: active.started_at,
        ended_at,
        game: active.game,
        auto: active.auto,
        has_fps,
        summary,
        insights,
        samples,
    }
}

fn avg_where(
    samples: &[&SessionSample],
    pick: impl Fn(&SessionSample) -> Option<f32>,
) -> Option<f64> {
    mean(samples.iter().filter_map(|s| pick(s)))
}

/// Temuan berbasis aturan. Sebab penurunan FPS dicari dengan membandingkan sampel
/// yang FPS-nya jatuh (< 70% rata-rata) dengan keadaan sensor di saat itu.
pub fn insights(
    samples: &[SessionSample],
    summary: &SessionSummary,
    has_fps: bool,
) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();

    if !has_fps {
        out.push(Finding::new("sess.no_fps", Level::Warn, json!({})));
    }

    if let Some(avg_fps) = summary.avg_fps.filter(|_| has_fps) {
        let low: Vec<&SessionSample> = samples
            .iter()
            .filter(|s| s.fps.is_some_and(|f| f64::from(f) < avg_fps * 0.7))
            .collect();

        if low.len() >= 3 {
            let share = low.len() as f64 / samples.len().max(1) as f64 * 100.0;
            let gpu = avg_where(&low, |s| s.gpu);
            let cpu = avg_where(&low, |s| s.cpu);
            let core = avg_where(&low, |s| s.max_core);
            let ram = avg_where(&low, |s| s.ram);
            let gpu_t = avg_where(&low, |s| s.gpu_temp);
            let cpu_t = avg_where(&low, |s| s.cpu_temp);

            let key = if gpu.is_some_and(|v| v >= 95.0) {
                "sess.drops_gpu_bound"
            } else if core.is_some_and(|v| v >= 90.0) || cpu.is_some_and(|v| v >= 90.0) {
                "sess.drops_cpu_bound"
            } else if ram.is_some_and(|v| v >= 92.0) {
                "sess.drops_ram"
            } else if gpu_t.is_some_and(|v| v >= 85.0) || cpu_t.is_some_and(|v| v >= 90.0) {
                "sess.drops_thermal"
            } else {
                "sess.drops_unknown"
            };

            out.push(Finding::new(
                key,
                Level::Warn,
                json!({
                    "count": low.len(),
                    "pct": r1(share),
                    "gpu": gpu.map(r1),
                    "cpu": cpu.map(r1),
                    "ram": ram.map(r1),
                }),
            ));
        }
    }

    // Suhu naik sepanjang sesi: bandingkan 20% awal dengan 20% akhir.
    if samples.len() >= 20 {
        let edge = samples.len() / 5;
        for (sensor, pick) in [
            (
                "gpu",
                (|s: &SessionSample| s.gpu_temp) as fn(&SessionSample) -> Option<f32>,
            ),
            ("cpu", |s: &SessionSample| s.cpu_temp),
        ] {
            let first = mean(samples[..edge].iter().filter_map(pick));
            let last = mean(samples[samples.len() - edge..].iter().filter_map(pick));
            if let (Some(first), Some(last)) = (first, last)
                && last - first >= 10.0
            {
                out.push(Finding::new(
                    "sess.thermal_rise",
                    Level::Warn,
                    json!({"sensor": sensor, "from": r1(first), "to": r1(last)}),
                ));
            }
        }
    }

    for (sensor, value, danger) in [
        ("gpu", summary.max_gpu_temp, 90.0),
        ("cpu", summary.max_cpu_temp, 90.0),
    ] {
        if let Some(max) = value {
            if max >= danger {
                out.push(Finding::new(
                    "sess.hot_peak",
                    Level::Danger,
                    json!({"sensor": sensor, "max": max}),
                ));
            } else if max >= 85.0 {
                out.push(Finding::new(
                    "sess.hot_peak",
                    Level::Warn,
                    json!({"sensor": sensor, "max": max}),
                ));
            }
        }
    }

    if let Some(ram) = summary.peak_ram_pct.filter(|v| *v >= 90.0) {
        out.push(Finding::new(
            "sess.ram_peak",
            Level::Warn,
            json!({"pct": ram}),
        ));
    }

    if summary.stutter_count >= 5 {
        out.push(Finding::new(
            "sess.stutter",
            Level::Warn,
            json!({"count": summary.stutter_count}),
        ));
    }

    if let (Some(wh), Some(watts)) = (summary.energy_wh, summary.avg_watts) {
        out.push(Finding::new(
            "sess.energy",
            Level::Safe,
            json!({"wh": wh, "avgW": watts}),
        ));
    }

    if out.iter().all(|f| f.level == Level::Safe) && has_fps {
        out.insert(0, Finding::new("sess.stable", Level::Safe, json!({})));
    }

    out
}

// ---------------------------------------------------------------- berkas

pub fn default_dir() -> PathBuf {
    crate::settings::default_path()
        .parent()
        .map(|dir| dir.join("sessions"))
        .unwrap_or_else(|| PathBuf::from("sessions"))
}

pub fn save(dir: &Path, file: &SessionFile) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let text = serde_json::to_string(file).map_err(io::Error::other)?;
    fs::write(dir.join(format!("{}.json", file.id)), text)
}

/// Daftar sesi, terbaru dulu. Berkas rusak dilewati, tidak menggagalkan daftar.
pub fn list(dir: &Path) -> Vec<SessionHeader> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut headers: Vec<SessionHeader> = entries
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| fs::read_to_string(entry.path()).ok())
        .filter_map(|text| serde_json::from_str::<SessionHeader>(&text).ok())
        .collect();

    headers.sort_by_key(|h| std::cmp::Reverse(h.started_at));
    headers
}

pub fn load(dir: &Path, id: &str) -> Result<SessionFile, String> {
    if !valid_id(id) {
        return Err("id sesi tidak valid".to_string());
    }
    let text = fs::read_to_string(dir.join(format!("{id}.json"))).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn delete(dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("id sesi tidak valid".to_string());
    }
    fs::remove_file(dir.join(format!("{id}.json"))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::model::Engine;
    use crate::sensors::{FpsLive, PartialMetrics};

    fn snapshot_at(at: u64, fps: Option<(&str, f32)>, gpu: f32) -> Snapshot {
        let partial = PartialMetrics {
            cpu_usage_pct: Some(40.0),
            gpu_load_pct: Some(gpu),
            ram_used_bytes: Some(8),
            ram_total_bytes: Some(16),
            fps: fps.map(|(process, fps)| FpsLive {
                process: process.to_string(),
                fps,
                frame_ms_avg: 1000.0 / fps,
                frame_ms_p99: 1500.0 / fps,
            }),
            ..Default::default()
        };
        Engine::new(2000).update(&partial, at)
    }

    fn recorder() -> SessionRecorder {
        SessionRecorder::new(
            std::env::temp_dir().join(format!("arxseus-sessions-{}", std::process::id())),
        )
    }

    #[test]
    fn id_validation_blocks_path_traversal() {
        assert!(valid_id("1764000000000"));
        assert!(!valid_id("../secret"));
        assert!(!valid_id(""));
        assert!(!valid_id("12a"));
    }

    #[test]
    fn auto_start_needs_sustained_fps_from_one_game() {
        let mut rec = recorder();
        let game = Some(("game.exe", 90.0));

        rec.on_tick(&snapshot_at(0, game, 90.0), &[], true);
        assert!(!rec.is_recording(), "baru satu sampel");
        rec.on_tick(&snapshot_at(5_000, game, 90.0), &[], true);
        assert!(!rec.is_recording());
        rec.on_tick(&snapshot_at(10_000, game, 90.0), &[], true);
        assert!(rec.is_recording(), "10 detik berturut-turut");
    }

    #[test]
    fn browsers_never_trigger_auto_start() {
        let mut rec = recorder();
        for step in 0..8 {
            rec.on_tick(
                &snapshot_at(step * 2000, Some(("chrome.exe", 60.0)), 20.0),
                &[],
                true,
            );
        }
        assert!(!rec.is_recording());
    }

    #[test]
    fn auto_start_can_be_disabled() {
        let mut rec = recorder();
        for step in 0..10 {
            rec.on_tick(
                &snapshot_at(step * 2000, Some(("game.exe", 90.0)), 90.0),
                &[],
                false,
            );
        }
        assert!(!rec.is_recording());
    }

    #[test]
    fn auto_session_stops_after_quiet_period_and_trims_menu_time() {
        let dir = std::env::temp_dir().join(format!("arxseus-sess-stop-{}", std::process::id()));
        let mut rec = SessionRecorder::new(dir.clone());
        let game = Some(("game.exe", 100.0));

        for step in 0..=15u64 {
            rec.on_tick(&snapshot_at(step * 2000, game, 95.0), &[], true);
        }
        assert!(rec.is_recording());

        let mut finished = None;
        for step in 16..=40u64 {
            if let Some(file) = rec.on_tick(&snapshot_at(step * 2000, None, 5.0), &[], true) {
                finished = Some(file);
                break;
            }
        }

        let file = finished.expect("sesi berhenti sendiri");
        assert!(file.has_fps);
        assert_eq!(file.game.as_deref(), Some("game.exe"));
        assert_eq!(
            file.ended_at, 32_000,
            "berakhir di awal masa hening, bukan 30 dtk sesudahnya"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn short_sessions_are_discarded() {
        let mut rec = recorder();
        rec.start(0, None, false);
        rec.on_tick(&snapshot_at(2000, None, 10.0), &[], false);
        assert!(rec.stop(5000).is_none());
    }

    #[test]
    fn manual_session_without_fps_is_flagged() {
        let dir = std::env::temp_dir().join(format!("arxseus-sess-manual-{}", std::process::id()));
        let mut rec = SessionRecorder::new(dir.clone());
        rec.start(0, None, false);
        for step in 1..=15u64 {
            rec.on_tick(&snapshot_at(step * 2000, None, 60.0), &[], false);
        }
        let file = rec.stop(30_000).expect("disimpan");
        assert!(!file.has_fps);
        assert_eq!(file.summary.avg_fps, None, "tidak ada FPS karangan");
        assert!(file.insights.iter().any(|f| f.key == "sess.no_fps"));
        assert_eq!(list(&dir).len(), 1);
        assert!(load(&dir, &file.id).is_ok());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn gpu_bound_drops_are_explained() {
        let make = |t: u32, fps: f32| SessionSample {
            t,
            fps: Some(fps),
            p99_ms: Some(1000.0 / fps),
            cpu: Some(40.0),
            max_core: Some(60.0),
            gpu: Some(if fps < 50.0 { 99.0 } else { 80.0 }),
            ram: Some(50.0),
            vram: None,
            cpu_temp: Some(60.0),
            gpu_temp: Some(70.0),
            cpu_w: None,
            gpu_w: None,
            total_w: None,
        };
        let samples: Vec<SessionSample> = (0..30)
            .map(|i| make(i, if i % 5 == 0 { 30.0 } else { 100.0 }))
            .collect();
        let summary = SessionSummary {
            avg_fps: Some(86.0),
            ..Default::default()
        };

        let found = insights(&samples, &summary, true);
        assert!(found.iter().any(|f| f.key == "sess.drops_gpu_bound"));
    }

    #[test]
    fn weighted_percentile_picks_the_tail() {
        let pairs = vec![(100.0, 10.0), (100.0, 12.0), (1.0, 80.0)];
        assert_eq!(weighted_percentile(&pairs, 0.99), Some(12.0));
        assert_eq!(weighted_percentile(&[], 0.99), None);
    }

    #[test]
    fn downsample_halves() {
        let mut samples: Vec<SessionSample> = (0..10)
            .map(|t| SessionSample {
                t,
                fps: None,
                p99_ms: None,
                cpu: None,
                max_core: None,
                gpu: None,
                ram: None,
                vram: None,
                cpu_temp: None,
                gpu_temp: None,
                cpu_w: None,
                gpu_w: None,
                total_w: None,
            })
            .collect();
        downsample(&mut samples);
        assert_eq!(samples.len(), 5);
    }
}
