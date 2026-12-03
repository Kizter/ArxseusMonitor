//! Otak analisis: riwayat singkat, Bottleneck Detective, analisis kinerja, dan
//! "Ask My PC".
//!
//! Semuanya **berbasis aturan dan berjalan offline** — bukan model bahasa. Setiap
//! kesimpulan menyertakan bukti angka yang bisa diperiksa, dan data yang tidak
//! terbaca tidak pernah dianggap nol (D33). Hasilnya berupa kunci i18n + parameter
//! (`Finding`), sama seperti `reasonKey` pada status kesehatan: Rust memutuskan,
//! frontend yang merangkai kalimat dalam ID/EN.
//!
//! Riwayat hanya 240 sampel terakhir di memori (±8 menit pada interval 2 detik),
//! tanpa disk — sesuai larangan "histori jangka panjang" di `DESIGN.md` §3.

use crate::health::Level;
use crate::monitor::model::{ProcessView, Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;

pub const HISTORY_CAP: usize = 240;

/// Satu temuan: kunci kalimat + parameter angkanya.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub key: String,
    pub level: Level,
    pub params: Value,
}

impl Finding {
    pub fn new(key: &str, level: Level, params: Value) -> Self {
        Self {
            key: key.to_string(),
            level,
            params,
        }
    }
}

// ------------------------------------------------------------------ riwayat

#[derive(Debug, Clone, Copy, Default)]
pub struct Sample {
    pub at: u64,
    pub cpu: Option<f64>,
    pub max_core: Option<f64>,
    pub ram: Option<f64>,
    pub gpu: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub disk_busy: Option<f64>,
    pub cpu_clock: Option<f64>,
    pub gpu_clock: Option<f64>,
    pub fps: Option<f64>,
}

impl Sample {
    pub fn from_snapshot(snapshot: &Snapshot) -> Self {
        Self {
            at: snapshot.at,
            cpu: snapshot.metrics.cpu.value,
            max_core: snapshot.cpu.max_core_pct,
            ram: snapshot.metrics.ram.value,
            gpu: snapshot.gpu.load_pct,
            cpu_temp: snapshot.metrics.cpu_temp.value,
            gpu_temp: snapshot.metrics.gpu_temp.value,
            disk_busy: snapshot.perf.as_ref().and_then(|p| p.disk_busy_pct),
            cpu_clock: snapshot.cpu.clock_mhz,
            gpu_clock: snapshot.gpu.clock_mhz,
            fps: snapshot.fps.as_ref().map(|f| f.fps),
        }
    }
}

#[derive(Debug, Default)]
pub struct History {
    samples: VecDeque<Sample>,
}

impl History {
    pub fn push(&mut self, sample: Sample) {
        if self.samples.len() >= HISTORY_CAP {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Nilai yang terbaca dari `last` sampel terakhir (yang `None` dilewati).
    pub fn series(&self, last: usize, pick: impl Fn(&Sample) -> Option<f64>) -> Vec<f64> {
        let skip = self.samples.len().saturating_sub(last);
        self.samples
            .iter()
            .skip(skip)
            .filter_map(&pick)
            .filter(|v| v.is_finite())
            .collect()
    }

    /// Selisih waktu (detik) antara sampel pertama dan terakhir yang dipakai.
    pub fn span_secs(&self, last: usize) -> u64 {
        let skip = self.samples.len().saturating_sub(last);
        let first = self.samples.iter().nth(skip).map(|s| s.at);
        let end = self.samples.back().map(|s| s.at);
        match (first, end) {
            (Some(a), Some(b)) if b >= a => (b - a) / 1000,
            _ => 0,
        }
    }
}

pub fn avg(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

pub fn peak(values: &[f64]) -> Option<f64> {
    values.iter().copied().reduce(f64::max)
}

fn r1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// Penurunan clock dibanding puncak riwayat (0–1); `None` bila datanya kurang.
fn clock_drop(history: &History, pick: impl Fn(&Sample) -> Option<f64> + Copy) -> Option<f64> {
    let all = history.series(HISTORY_CAP, pick);
    let recent = history.series(5, pick);
    if all.len() < 10 || recent.is_empty() {
        return None;
    }
    let top = peak(&all)?;
    let now = avg(&recent)?;
    (top > 0.0).then(|| ((top - now) / top).clamp(0.0, 1.0))
}

fn top_ram(snapshot: &Snapshot) -> Option<&ProcessView> {
    snapshot.processes.iter().max_by_key(|p| p.ram_bytes)
}

fn top_cpu(snapshot: &Snapshot) -> Option<&ProcessView> {
    snapshot
        .processes
        .iter()
        .filter(|p| p.cpu_pct > 0.0)
        .max_by(|a, b| a.cpu_pct.total_cmp(&b.cpu_pct))
}

fn gb(bytes: u64) -> f64 {
    r1(bytes as f64 / 1024.0_f64.powi(3))
}

fn mb(bytes: u64) -> f64 {
    (bytes as f64 / 1024.0 / 1024.0).round()
}

// -------------------------------------------------------------- bottleneck

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bottleneck {
    /// `gpu` | `cpu_all` | `cpu_single` | `ram` | `vram` | `disk` | `thermal_cpu` |
    /// `thermal_gpu` | `none` | `idle` | `unknown`
    pub verdict: String,
    pub level: Level,
    /// 0–100: seberapa kuat buktinya (bukan kepastian).
    pub confidence: u8,
    pub evidence: Vec<Finding>,
    pub actions: Vec<String>,
}

struct Candidate {
    verdict: &'static str,
    score: u8,
    evidence: Vec<Finding>,
    actions: &'static [&'static str],
}

pub fn bottleneck(snapshot: &Snapshot, history: &History) -> Bottleneck {
    const WINDOW: usize = 15;

    let cpu = avg(&history.series(WINDOW, |s| s.cpu)).or(snapshot.metrics.cpu.value);
    let core = avg(&history.series(WINDOW, |s| s.max_core)).or(snapshot.cpu.max_core_pct);
    let gpu = avg(&history.series(WINDOW, |s| s.gpu)).or(snapshot.gpu.load_pct);
    let ram = avg(&history.series(WINDOW, |s| s.ram)).or(snapshot.metrics.ram.value);
    let vram = snapshot.gpu.vram_pct;
    let disk = avg(&history.series(WINDOW, |s| s.disk_busy))
        .or(snapshot.perf.as_ref().and_then(|p| p.disk_busy_pct));
    let cpu_temp = peak(&history.series(WINDOW, |s| s.cpu_temp)).or(snapshot.metrics.cpu_temp.value);
    let gpu_temp = peak(&history.series(WINDOW, |s| s.gpu_temp)).or(snapshot.metrics.gpu_temp.value);
    let pages = snapshot.perf.as_ref().and_then(|p| p.pages_per_sec).unwrap_or(0.0);
    let queue = snapshot.perf.as_ref().and_then(|p| p.disk_queue);
    let fps = snapshot.fps.as_ref().map(|f| f.fps);

    let Some(cpu_value) = cpu else {
        return Bottleneck {
            verdict: "unknown".into(),
            level: Level::Unknown,
            confidence: 0,
            evidence: Vec::new(),
            actions: Vec::new(),
        };
    };

    let mut candidates: Vec<Candidate> = Vec::new();

    // Panas: yang paling cepat menurunkan kinerja diam-diam (throttling).
    if let Some(temp) = cpu_temp {
        let drop = clock_drop(history, |s| s.cpu_clock);
        let score = if temp >= 95.0 {
            95
        } else if temp >= 90.0 {
            85
        } else if temp >= 85.0 && drop.is_some_and(|d| d >= 0.12) {
            80
        } else {
            0
        };
        if score > 0 {
            let mut evidence = vec![Finding::new(
                "bn.ev.temp",
                Level::Danger,
                json!({"sensor": "cpu", "value": r1(temp)}),
            )];
            if let Some(d) = drop.filter(|d| *d >= 0.05) {
                evidence.push(Finding::new(
                    "bn.ev.clock_drop",
                    Level::Warn,
                    json!({"sensor": "cpu", "pct": r1(d * 100.0)}),
                ));
            }
            candidates.push(Candidate {
                verdict: "thermal_cpu",
                score,
                evidence,
                actions: &["clean_dust", "improve_airflow", "check_power_plan"],
            });
        }
    }

    if let Some(temp) = gpu_temp {
        let drop = clock_drop(history, |s| s.gpu_clock);
        let score = if temp >= 92.0 {
            90
        } else if temp >= 85.0 && drop.is_some_and(|d| d >= 0.10) {
            80
        } else {
            0
        };
        if score > 0 {
            let mut evidence = vec![Finding::new(
                "bn.ev.temp",
                Level::Danger,
                json!({"sensor": "gpu", "value": r1(temp)}),
            )];
            if let Some(d) = drop.filter(|d| *d >= 0.05) {
                evidence.push(Finding::new(
                    "bn.ev.clock_drop",
                    Level::Warn,
                    json!({"sensor": "gpu", "pct": r1(d * 100.0)}),
                ));
            }
            candidates.push(Candidate {
                verdict: "thermal_gpu",
                score,
                evidence,
                actions: &["clean_dust", "improve_airflow", "custom_fan_curve"],
            });
        }
    }

    if let Some(ram_value) = ram {
        let paging = pages >= 1000.0;
        let score = if ram_value >= 95.0 {
            95
        } else if ram_value >= 90.0 {
            if paging { 90 } else { 80 }
        } else if ram_value >= 85.0 && paging {
            70
        } else {
            0
        };
        if score > 0 {
            let mut evidence = vec![Finding::new(
                "bn.ev.ram",
                Level::Danger,
                json!({"value": r1(ram_value)}),
            )];
            if paging {
                evidence.push(Finding::new(
                    "bn.ev.paging",
                    Level::Warn,
                    json!({"value": pages.round()}),
                ));
            }
            candidates.push(Candidate {
                verdict: "ram",
                score,
                evidence,
                actions: &["close_background", "check_top_process", "consider_more_ram"],
            });
        }
    }

    if let Some(vram_value) = vram {
        let score = if vram_value >= 97.0 {
            85
        } else if vram_value >= 92.0 {
            70
        } else {
            0
        };
        if score > 0 {
            candidates.push(Candidate {
                verdict: "vram",
                score,
                evidence: vec![Finding::new(
                    "bn.ev.vram",
                    Level::Warn,
                    json!({"value": r1(vram_value)}),
                )],
                actions: &["lower_textures", "close_gpu_apps"],
            });
        }
    }

    if let Some(busy) = disk {
        let queued = queue.is_some_and(|q| q >= 2.0);
        let score = if busy >= 95.0 {
            85
        } else if busy >= 85.0 && queued {
            75
        } else if busy >= 85.0 {
            65
        } else {
            0
        };
        if score > 0 {
            let mut evidence = vec![Finding::new(
                "bn.ev.disk",
                Level::Warn,
                json!({"value": r1(busy)}),
            )];
            if let Some(q) = queue.filter(|q| *q >= 2.0) {
                evidence.push(Finding::new("bn.ev.queue", Level::Warn, json!({"value": q})));
            }
            candidates.push(Candidate {
                verdict: "disk",
                score,
                evidence,
                actions: &["check_top_process", "move_to_ssd", "free_disk_space"],
            });
        }
    }

    if let Some(gpu_value) = gpu {
        let cpu_has_room = cpu_value < 85.0 && core.is_none_or(|c| c < 95.0);
        let score = if gpu_value >= 95.0 && cpu_has_room {
            if fps.is_some_and(|f| f < 60.0) { 85 } else { 80 }
        } else if gpu_value >= 90.0 && cpu_value < 70.0 {
            65
        } else {
            0
        };
        if score > 0 {
            let mut evidence = vec![
                Finding::new("bn.ev.gpu_load", Level::Warn, json!({"value": r1(gpu_value)})),
                Finding::new("bn.ev.cpu_load", Level::Safe, json!({"value": r1(cpu_value)})),
            ];
            if let Some(f) = fps {
                evidence.push(Finding::new("bn.ev.fps", Level::Safe, json!({"value": r1(f)})));
            }
            candidates.push(Candidate {
                verdict: "gpu",
                score,
                evidence,
                actions: &["lower_graphics", "update_gpu_driver", "cap_fps"],
            });
        }
    }

    if let Some(core_value) = core {
        if core_value >= 95.0 && cpu_value < 70.0 && gpu.is_none_or(|g| g < 90.0) {
            candidates.push(Candidate {
                verdict: "cpu_single",
                score: 75,
                evidence: vec![
                    Finding::new("bn.ev.core_max", Level::Warn, json!({"value": r1(core_value)})),
                    Finding::new("bn.ev.cpu_load", Level::Safe, json!({"value": r1(cpu_value)})),
                ],
                actions: &["lower_cpu_heavy_settings", "check_top_process"],
            });
        }
    }

    if cpu_value >= 85.0 && gpu.is_none_or(|g| g < 90.0) {
        let score = if cpu_value >= 92.0 { 80 } else { 65 };
        let mut evidence = vec![Finding::new(
            "bn.ev.cpu_load",
            Level::Warn,
            json!({"value": r1(cpu_value)}),
        )];
        if let Some(g) = gpu {
            evidence.push(Finding::new("bn.ev.gpu_load", Level::Safe, json!({"value": r1(g)})));
        }
        candidates.push(Candidate {
            verdict: "cpu_all",
            score,
            evidence,
            actions: &["close_background", "check_top_process"],
        });
    }

    let best = candidates.into_iter().max_by_key(|candidate| candidate.score);

    match best {
        Some(candidate) if candidate.score >= 50 => Bottleneck {
            verdict: candidate.verdict.to_string(),
            level: if candidate.score >= 85 { Level::Danger } else { Level::Warn },
            confidence: candidate.score,
            evidence: candidate.evidence,
            actions: candidate.actions.iter().map(|a| a.to_string()).collect(),
        },
        _ => {
            let idle = cpu_value < 20.0 && gpu.is_none_or(|g| g < 30.0) && ram.is_none_or(|r| r < 80.0);
            let mut evidence = vec![Finding::new(
                "bn.ev.cpu_load",
                Level::Safe,
                json!({"value": r1(cpu_value)}),
            )];
            if let Some(g) = gpu {
                evidence.push(Finding::new("bn.ev.gpu_load", Level::Safe, json!({"value": r1(g)})));
            }
            if let Some(r) = ram {
                evidence.push(Finding::new("bn.ev.ram", Level::Safe, json!({"value": r1(r)})));
            }
            Bottleneck {
                verdict: if idle { "idle" } else { "none" }.to_string(),
                level: Level::Safe,
                confidence: 60,
                evidence,
                actions: Vec::new(),
            }
        }
    }
}

// ----------------------------------------------------------- analisis kinerja

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfAnalysis {
    pub score: u8,
    pub level: Level,
    pub findings: Vec<Finding>,
    pub actions: Vec<String>,
    /// Lama jendela riwayat yang dipakai (detik).
    pub window_secs: u64,
}

fn rank(level: Level) -> u8 {
    match level {
        Level::Danger => 3,
        Level::Warn => 2,
        Level::Safe => 1,
        Level::Unknown => 0,
    }
}

pub fn analyze(snapshot: &Snapshot, history: &History) -> PerfAnalysis {
    const WINDOW: usize = 30;

    let mut findings: Vec<Finding> = Vec::new();
    let mut penalty: i32 = 0;
    let mut actions: Vec<&'static str> = Vec::new();

    let cpu = avg(&history.series(WINDOW, |s| s.cpu)).or(snapshot.metrics.cpu.value);
    if let Some(value) = cpu {
        if value >= 95.0 {
            penalty += 25;
            findings.push(Finding::new("perf.cpu_busy", Level::Danger, json!({"avg": r1(value)})));
            actions.push("close_background");
        } else if value >= 85.0 {
            penalty += 12;
            findings.push(Finding::new("perf.cpu_busy", Level::Warn, json!({"avg": r1(value)})));
            actions.push("close_background");
        }
    }

    if let Some(value) = snapshot.metrics.ram.value {
        let free = match (snapshot.device.ram_total_bytes, snapshot.device.ram_used_bytes) {
            (Some(total), Some(used)) => gb(total.saturating_sub(used)),
            _ => 0.0,
        };
        if value >= 92.0 {
            penalty += 25;
            findings.push(Finding::new(
                "perf.ram_high",
                Level::Danger,
                json!({"pct": r1(value), "freeGb": free}),
            ));
            actions.push("close_background");
        } else if value >= 80.0 {
            penalty += 10;
            findings.push(Finding::new(
                "perf.ram_high",
                Level::Warn,
                json!({"pct": r1(value), "freeGb": free}),
            ));
            actions.push("close_background");
        }
    }

    if let Some(disk) = snapshot
        .disks
        .iter()
        .min_by(|a, b| a.free_pct.total_cmp(&b.free_pct))
    {
        if disk.free_pct < 8.0 {
            penalty += 20;
            findings.push(Finding::new(
                "perf.disk_low",
                Level::Danger,
                json!({"mount": disk.mount, "freePct": disk.free_pct}),
            ));
            actions.push("free_disk_space");
        } else if disk.free_pct < 15.0 {
            penalty += 8;
            findings.push(Finding::new(
                "perf.disk_low",
                Level::Warn,
                json!({"mount": disk.mount, "freePct": disk.free_pct}),
            ));
            actions.push("free_disk_space");
        }
    }

    if let Some(busy) = avg(&history.series(WINDOW, |s| s.disk_busy)) {
        if busy >= 80.0 {
            penalty += 12;
            findings.push(Finding::new("perf.disk_busy", Level::Warn, json!({"avg": r1(busy)})));
            actions.push("check_top_process");
        }
    }

    if let Some(temp) = peak(&history.series(WINDOW, |s| s.cpu_temp)) {
        if temp >= 90.0 {
            penalty += 20;
            findings.push(Finding::new("perf.cpu_hot", Level::Danger, json!({"value": r1(temp)})));
            actions.push("clean_dust");
        } else if temp >= 80.0 {
            penalty += 8;
            findings.push(Finding::new("perf.cpu_hot", Level::Warn, json!({"value": r1(temp)})));
            actions.push("improve_airflow");
        }
    }

    if let Some(temp) = peak(&history.series(WINDOW, |s| s.gpu_temp)) {
        if temp >= 90.0 {
            penalty += 20;
            findings.push(Finding::new("perf.gpu_hot", Level::Danger, json!({"value": r1(temp)})));
            actions.push("clean_dust");
        } else if temp >= 85.0 {
            penalty += 8;
            findings.push(Finding::new("perf.gpu_hot", Level::Warn, json!({"value": r1(temp)})));
            actions.push("improve_airflow");
        }
    }

    if let Some(secs) = snapshot.device.uptime_secs {
        let days = secs / 86_400;
        if days >= 14 {
            penalty += 5;
            findings.push(Finding::new("perf.uptime_long", Level::Warn, json!({"days": days})));
            actions.push("restart_pc");
        }
    }

    if let (Some(process), Some(total)) = (top_ram(snapshot), snapshot.device.ram_total_bytes) {
        let share = process.ram_bytes as f64 / total.max(1) as f64 * 100.0;
        if share >= 25.0 {
            penalty += 6;
            findings.push(Finding::new(
                "perf.heavy_process",
                Level::Warn,
                json!({"name": process.name, "ramMb": mb(process.ram_bytes), "pct": r1(share)}),
            ));
            actions.push("check_top_process");
        }
    }

    // Cache RAM besar itu normal: dijelaskan supaya tidak disangka "RAM bocor".
    if let (Some(perf), Some(total)) = (snapshot.perf.as_ref(), snapshot.device.ram_total_bytes) {
        if let Some(standby) = perf.standby_bytes {
            if standby as f64 / total.max(1) as f64 >= 0.25 {
                findings.push(Finding::new(
                    "perf.cache_info",
                    Level::Safe,
                    json!({"standbyMb": mb(standby)}),
                ));
            }
        }
    }

    let score = (100 - penalty).clamp(0, 100) as u8;
    let level = if score >= 80 {
        Level::Safe
    } else if score >= 55 {
        Level::Warn
    } else {
        Level::Danger
    };

    if findings.iter().all(|f| f.level == Level::Safe) {
        findings.insert(0, Finding::new("perf.all_good", Level::Safe, json!({})));
    }
    findings.sort_by_key(|f| std::cmp::Reverse(rank(f.level)));

    let mut unique: Vec<String> = Vec::new();
    for action in actions {
        if !unique.iter().any(|a| a == action) {
            unique.push(action.to_string());
        }
    }

    PerfAnalysis {
        score,
        level,
        findings,
        actions: unique,
        window_secs: history.span_secs(WINDOW),
    }
}

// ------------------------------------------------------------------ Ask My PC

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// Intent yang dikenali, atau `unknown`.
    pub intent: String,
    pub level: Level,
    /// Kunci kalimat judul jawaban + parameternya.
    pub headline: String,
    pub headline_params: Value,
    pub findings: Vec<Finding>,
    pub actions: Vec<String>,
}

fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Kenali maksud pertanyaan bebas (Indonesia/Inggris). Pencocokan per kata utuh,
/// supaya "program" tidak dianggap "ram" dan "template" tidak dianggap "temp".
pub fn detect_intent(text: &str) -> Option<&'static str> {
    let words = tokens(text);
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));

    let game = has(&["game", "games", "gaming", "gim", "bermain", "main"]);
    if game
        && has(&[
            "siap", "ready", "layak", "cocok", "sanggup", "capable", "mampu", "bisa", "cukup",
        ])
    {
        return Some("game_ready");
    }

    if has(&[
        "suhu", "panas", "temperature", "temp", "hot", "overheat", "overheating", "memanas",
        "kepanasan",
    ]) {
        let gpu = has(&["gpu", "vga", "grafis", "graphic", "graphics", "kartu"]);
        let cpu = has(&["cpu", "prosesor", "processor"]);
        return Some(if cpu && !gpu { "cpu_temp_up" } else { "gpu_temp_up" });
    }

    if has(&["ram", "memori", "memory"]) {
        return Some("top_ram");
    }

    if has(&[
        "lambat", "lemot", "lag", "laggy", "pelan", "berat", "slow", "freeze", "hang", "macet",
        "tersendat", "sluggish",
    ]) {
        return Some("why_slow");
    }

    None
}

pub fn answer(intent: &str, snapshot: &Snapshot, history: &History) -> Answer {
    match intent {
        "why_slow" => why_slow(snapshot, history),
        "top_ram" => top_ram_answer(snapshot),
        "gpu_temp_up" => temp_answer(snapshot, history, "gpu"),
        "cpu_temp_up" => temp_answer(snapshot, history, "cpu"),
        "game_ready" => game_ready(snapshot, history),
        _ => Answer {
            intent: "unknown".into(),
            level: Level::Unknown,
            headline: "ask.unknown".into(),
            headline_params: json!({}),
            findings: Vec::new(),
            actions: Vec::new(),
        },
    }
}

fn why_slow(snapshot: &Snapshot, history: &History) -> Answer {
    let verdict = bottleneck(snapshot, history);
    let analysis = analyze(snapshot, history);

    let mut findings: Vec<Finding> = Vec::new();
    let mut actions: Vec<String> = Vec::new();

    if verdict.verdict != "none" && verdict.verdict != "idle" && verdict.verdict != "unknown" {
        findings.push(Finding::new(
            "ask.slow.bottleneck",
            verdict.level,
            json!({"verdict": verdict.verdict}),
        ));
        actions.extend(verdict.actions.iter().cloned());
    }

    for finding in analysis.findings.iter().filter(|f| f.level != Level::Safe) {
        findings.push(finding.clone());
    }
    for action in &analysis.actions {
        if !actions.contains(action) {
            actions.push(action.clone());
        }
    }

    if let Some(process) = top_cpu(snapshot) {
        if process.cpu_pct >= 25.0 {
            findings.push(Finding::new(
                "ask.slow.cpu_process",
                Level::Warn,
                json!({"name": process.name, "pct": process.cpu_pct}),
            ));
        }
    }

    findings.truncate(6);
    let worst = findings.iter().map(|f| f.level).max_by_key(|l| rank(*l));

    match worst {
        Some(level) => Answer {
            intent: "why_slow".into(),
            level,
            headline: "ask.slow.found".into(),
            headline_params: json!({"count": findings.len()}),
            findings,
            actions,
        },
        None => Answer {
            intent: "why_slow".into(),
            level: Level::Safe,
            headline: "ask.slow.none".into(),
            headline_params: json!({}),
            findings: vec![Finding::new("ask.slow.nothing_now", Level::Safe, json!({}))],
            actions: vec!["use_session_replay".into(), "check_startup_apps".into()],
        },
    }
}

fn top_ram_answer(snapshot: &Snapshot) -> Answer {
    let mut processes: Vec<&ProcessView> = snapshot.processes.iter().collect();
    processes.sort_by(|a, b| b.ram_bytes.cmp(&a.ram_bytes));

    let total = snapshot.device.ram_total_bytes.unwrap_or(0);
    if processes.is_empty() || total == 0 {
        return Answer {
            intent: "top_ram".into(),
            level: Level::Unknown,
            headline: "ask.ram.nodata".into(),
            headline_params: json!({}),
            findings: Vec::new(),
            actions: Vec::new(),
        };
    }

    let mut findings: Vec<Finding> = Vec::new();
    if let Some(used) = snapshot.device.ram_used_bytes {
        findings.push(Finding::new(
            "ask.ram.total",
            snapshot.metrics.ram.level,
            json!({"usedGb": gb(used), "totalGb": gb(total), "pct": snapshot.metrics.ram.value}),
        ));
    }

    for process in processes.iter().take(5) {
        let share = process.ram_bytes as f64 / total as f64 * 100.0;
        let level = if share >= 40.0 {
            Level::Danger
        } else if share >= 25.0 {
            Level::Warn
        } else {
            Level::Safe
        };
        findings.push(Finding::new(
            "ask.ram.proc",
            level,
            json!({"name": process.name, "count": process.count, "ramMb": mb(process.ram_bytes), "pct": r1(share)}),
        ));
    }

    let top = processes[0];
    let is_browser = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi"]
        .iter()
        .any(|b| top.name.to_ascii_lowercase().contains(b));

    Answer {
        intent: "top_ram".into(),
        level: snapshot.metrics.ram.level,
        headline: "ask.ram.top".into(),
        headline_params: json!({
            "name": top.name,
            "ramMb": mb(top.ram_bytes),
            "pct": r1(top.ram_bytes as f64 / total as f64 * 100.0),
        }),
        findings,
        actions: vec![if is_browser { "close_tabs" } else { "close_app" }.into()],
    }
}

fn temp_answer(snapshot: &Snapshot, history: &History, which: &str) -> Answer {
    let is_gpu = which == "gpu";
    let intent = if is_gpu { "gpu_temp_up" } else { "cpu_temp_up" };
    let pick_temp = |s: &Sample| if is_gpu { s.gpu_temp } else { s.cpu_temp };
    let pick_load = |s: &Sample| if is_gpu { s.gpu } else { s.cpu };
    let now_temp = if is_gpu {
        snapshot.metrics.gpu_temp.value
    } else {
        snapshot.metrics.cpu_temp.value
    };

    let Some(temp) = now_temp else {
        return Answer {
            intent: intent.into(),
            level: Level::Unknown,
            headline: "ask.temp.nodata".into(),
            headline_params: json!({"which": which}),
            findings: Vec::new(),
            actions: if is_gpu { Vec::new() } else { vec!["enable_driver".into()] },
        };
    };

    let temps = history.series(60, pick_temp);
    let start = temps.iter().take(5).copied().collect::<Vec<_>>();
    let delta = avg(&start).map(|first| temp - first).unwrap_or(0.0);
    let minutes = history.span_secs(60) as f64 / 60.0;
    let load = avg(&history.series(15, pick_load));
    let other_temp = if is_gpu { snapshot.metrics.cpu_temp.value } else { snapshot.metrics.gpu_temp.value };
    let fan_pct = if is_gpu { snapshot.gpu.fan_pct } else { None };
    let clock = clock_drop(history, |s| if is_gpu { s.gpu_clock } else { s.cpu_clock });

    let mut findings = vec![Finding::new(
        "ask.temp.now",
        if temp >= 90.0 { Level::Danger } else if temp >= 80.0 { Level::Warn } else { Level::Safe },
        json!({"which": which, "temp": r1(temp), "delta": r1(delta), "minutes": r1(minutes)}),
    )];
    let mut actions: Vec<String> = Vec::new();

    let mut cause_found = false;
    if let Some(load_value) = load {
        if load_value >= 80.0 {
            findings.push(Finding::new(
                "ask.temp.cause_load",
                Level::Safe,
                json!({"which": which, "load": r1(load_value)}),
            ));
            cause_found = true;
        } else if temp >= 75.0 && load_value < 40.0 {
            findings.push(Finding::new(
                "ask.temp.cause_cooling",
                Level::Warn,
                json!({"which": which, "load": r1(load_value)}),
            ));
            actions.push("clean_dust".into());
            actions.push("repaste_if_old".into());
            cause_found = true;
        } else if delta >= 8.0 {
            let name = top_cpu(snapshot).map(|p| p.name.clone()).unwrap_or_default();
            findings.push(Finding::new(
                "ask.temp.cause_background",
                Level::Warn,
                json!({"which": which, "load": r1(load_value), "name": name}),
            ));
            actions.push("check_top_process".into());
            cause_found = true;
        }
    }

    if let Some(fan) = fan_pct {
        if fan < 40.0 && temp >= 75.0 {
            findings.push(Finding::new("ask.temp.cause_fan", Level::Warn, json!({"fan": r1(fan)})));
            actions.push("custom_fan_curve".into());
            cause_found = true;
        }
    }

    if let Some(other) = other_temp {
        if other >= 75.0 && temp >= 75.0 {
            findings.push(Finding::new("ask.temp.cause_airflow", Level::Warn, json!({"other": r1(other)})));
            actions.push("improve_airflow".into());
            cause_found = true;
        }
    }

    if let Some(drop) = clock.filter(|d| *d >= 0.10) {
        findings.push(Finding::new(
            "ask.temp.cause_throttle",
            Level::Warn,
            json!({"which": which, "pct": r1(drop * 100.0)}),
        ));
        cause_found = true;
    }

    if !cause_found {
        findings.push(Finding::new("ask.temp.cause_unclear", Level::Safe, json!({})));
    }

    let level = findings.iter().map(|f| f.level).max_by_key(|l| rank(*l)).unwrap_or(Level::Safe);
    let rising = delta >= 3.0;

    Answer {
        intent: intent.into(),
        level,
        headline: if rising { "ask.temp.up" } else { "ask.temp.stable" }.into(),
        headline_params: json!({"which": which, "temp": r1(temp), "delta": r1(delta)}),
        findings,
        actions,
    }
}

fn game_ready(snapshot: &Snapshot, history: &History) -> Answer {
    let mut findings: Vec<Finding> = Vec::new();
    let mut actions: Vec<String> = Vec::new();

    // GPU + VRAM
    match snapshot.gpu.vram_total_bytes {
        Some(total) => {
            let total_gb = gb(total);
            let level = if total_gb >= 6.0 {
                Level::Safe
            } else if total_gb >= 4.0 {
                Level::Warn
            } else {
                Level::Danger
            };
            findings.push(Finding::new(
                "ready.gpu",
                level,
                json!({"name": snapshot.device.gpu_name, "vramGb": total_gb}),
            ));
        }
        None => findings.push(Finding::new(
            "ready.gpu_unknown",
            Level::Warn,
            json!({"name": snapshot.device.gpu_name}),
        )),
    }

    // RAM total dan sisa
    if let (Some(total), Some(used)) = (snapshot.device.ram_total_bytes, snapshot.device.ram_used_bytes) {
        let total_gb = gb(total);
        let free_gb = gb(total.saturating_sub(used));
        let level = if total_gb < 8.0 {
            Level::Danger
        } else if total_gb < 16.0 || free_gb < 4.0 {
            Level::Warn
        } else {
            Level::Safe
        };
        findings.push(Finding::new("ready.ram", level, json!({"totalGb": total_gb, "freeGb": free_gb})));
        if free_gb < 4.0 {
            actions.push("close_background".into());
        }
    }

    // Beban latar
    if let Some(cpu) = avg(&history.series(10, |s| s.cpu)).or(snapshot.metrics.cpu.value) {
        let level = if cpu < 30.0 {
            Level::Safe
        } else if cpu < 60.0 {
            Level::Warn
        } else {
            Level::Danger
        };
        findings.push(Finding::new("ready.cpu_idle", level, json!({"cpu": r1(cpu)})));
        if cpu >= 30.0 {
            actions.push("close_background".into());
        }
    }

    // Disk: utamakan C:, kalau tidak ada pakai yang paling penuh.
    let disk = snapshot
        .disks
        .iter()
        .find(|d| d.mount.to_ascii_uppercase().starts_with('C'))
        .or_else(|| snapshot.disks.iter().min_by(|a, b| a.free_pct.total_cmp(&b.free_pct)));
    if let Some(disk) = disk {
        let free_gb = gb(disk.free_bytes);
        let level = if disk.free_pct < 8.0 {
            Level::Danger
        } else if disk.free_pct < 15.0 || free_gb < 30.0 {
            Level::Warn
        } else {
            Level::Safe
        };
        findings.push(Finding::new(
            "ready.disk",
            level,
            json!({"mount": disk.mount, "freeGb": free_gb, "freePct": disk.free_pct}),
        ));
        if level != Level::Safe {
            actions.push("free_disk_space".into());
        }
    }

    // Suhu saat ini (belum bermain)
    let cpu_t = snapshot.metrics.cpu_temp.value;
    let gpu_t = snapshot.metrics.gpu_temp.value;
    if cpu_t.is_some() || gpu_t.is_some() {
        let hottest = [cpu_t, gpu_t].into_iter().flatten().fold(0.0_f64, f64::max);
        let level = if hottest >= 85.0 {
            Level::Danger
        } else if hottest >= 70.0 {
            Level::Warn
        } else {
            Level::Safe
        };
        findings.push(Finding::new(
            "ready.temps",
            level,
            json!({"cpu": cpu_t.map(r1), "gpu": gpu_t.map(r1)}),
        ));
        if level != Level::Safe {
            actions.push("improve_airflow".into());
        }
    } else {
        findings.push(Finding::new("ready.temps_unknown", Level::Warn, json!({})));
        actions.push("enable_driver".into());
    }

    // Laptop di baterai
    if let Some(battery) = &snapshot.battery {
        if !battery.on_ac {
            findings.push(Finding::new("ready.on_battery", Level::Warn, json!({"percent": battery.percent})));
            actions.push("plug_in_power".into());
        }
    }

    // Alat ukur FPS
    if !snapshot.helper.running || !snapshot.helper.fps_enabled {
        findings.push(Finding::new("ready.fps_tool_missing", Level::Safe, json!({})));
    }

    let worst = findings.iter().map(|f| f.level).max_by_key(|l| rank(*l)).unwrap_or(Level::Safe);
    let headline = match worst {
        Level::Danger => "ask.ready.no",
        Level::Warn => "ask.ready.notes",
        _ => "ask.ready.yes",
    };

    // Urutkan: masalah dulu.
    findings.sort_by_key(|f| std::cmp::Reverse(rank(f.level)));
    let mut unique: Vec<String> = Vec::new();
    for action in actions {
        if !unique.contains(&action) {
            unique.push(action);
        }
    }

    Answer {
        intent: "game_ready".into(),
        level: worst,
        headline: headline.into(),
        headline_params: json!({}),
        findings,
        actions: unique,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::model::Engine;
    use crate::sensors::{PartialMetrics, ProcessInfo};

    fn snap(partial: PartialMetrics) -> Snapshot {
        Engine::new(2000).update(&partial, 1_000)
    }

    fn history_of(snapshot: &Snapshot, times: usize) -> History {
        let mut history = History::default();
        for step in 0..times {
            let mut sample = Sample::from_snapshot(snapshot);
            sample.at = step as u64 * 2000;
            history.push(sample);
        }
        history
    }

    #[test]
    fn gpu_bound_when_gpu_saturated_and_cpu_has_room() {
        let partial = PartialMetrics {
            cpu_usage_pct: Some(40.0),
            cpu_max_core_pct: Some(70.0),
            gpu_load_pct: Some(99.0),
            ram_used_bytes: Some(8),
            ram_total_bytes: Some(16),
            ..Default::default()
        };
        let snapshot = snap(partial);
        let verdict = bottleneck(&snapshot, &history_of(&snapshot, 20));
        assert_eq!(verdict.verdict, "gpu");
        assert!(verdict.confidence >= 80);
    }

    #[test]
    fn single_thread_bound_when_one_core_is_pegged() {
        let partial = PartialMetrics {
            cpu_usage_pct: Some(30.0),
            cpu_max_core_pct: Some(100.0),
            gpu_load_pct: Some(50.0),
            ..Default::default()
        };
        let snapshot = snap(partial);
        let verdict = bottleneck(&snapshot, &history_of(&snapshot, 20));
        assert_eq!(verdict.verdict, "cpu_single");
    }

    #[test]
    fn ram_pressure_wins_over_cpu() {
        let partial = PartialMetrics {
            cpu_usage_pct: Some(88.0),
            ram_used_bytes: Some(96),
            ram_total_bytes: Some(100),
            ..Default::default()
        };
        let snapshot = snap(partial);
        let verdict = bottleneck(&snapshot, &history_of(&snapshot, 20));
        assert_eq!(verdict.verdict, "ram");
    }

    #[test]
    fn balanced_light_load_is_idle_not_a_bottleneck() {
        let partial = PartialMetrics {
            cpu_usage_pct: Some(8.0),
            ram_used_bytes: Some(40),
            ram_total_bytes: Some(100),
            ..Default::default()
        };
        let snapshot = snap(partial);
        let verdict = bottleneck(&snapshot, &history_of(&snapshot, 20));
        assert_eq!(verdict.verdict, "idle");
        assert_eq!(verdict.level, Level::Safe);
    }

    #[test]
    fn no_data_is_unknown() {
        let snapshot = snap(PartialMetrics::default());
        assert_eq!(bottleneck(&snapshot, &History::default()).verdict, "unknown");
    }

    #[test]
    fn analysis_score_drops_with_problems() {
        let healthy = snap(PartialMetrics {
            cpu_usage_pct: Some(10.0),
            ram_used_bytes: Some(30),
            ram_total_bytes: Some(100),
            ..Default::default()
        });
        let stressed = snap(PartialMetrics {
            cpu_usage_pct: Some(97.0),
            ram_used_bytes: Some(95),
            ram_total_bytes: Some(100),
            ..Default::default()
        });

        let good = analyze(&healthy, &history_of(&healthy, 10));
        let bad = analyze(&stressed, &history_of(&stressed, 10));
        assert_eq!(good.score, 100);
        assert_eq!(good.findings[0].key, "perf.all_good");
        assert!(bad.score <= 55, "skor = {}", bad.score);
        assert_eq!(bad.level, Level::Danger);
    }

    #[test]
    fn detects_the_four_example_questions() {
        assert_eq!(detect_intent("Mengapa PC saya lambat?"), Some("why_slow"));
        assert_eq!(
            detect_intent("Aplikasi apa yang paling banyak memakai RAM?"),
            Some("top_ram")
        );
        assert_eq!(detect_intent("Mengapa suhu GPU meningkat?"), Some("gpu_temp_up"));
        assert_eq!(detect_intent("Apakah PC saya siap untuk gaming?"), Some("game_ready"));
        assert_eq!(detect_intent("why is my cpu so hot"), Some("cpu_temp_up"));
    }

    #[test]
    fn whole_word_matching_avoids_false_positives() {
        assert_eq!(detect_intent("buka program template"), None);
        assert_eq!(detect_intent("cuaca hari ini"), None);
    }

    #[test]
    fn top_ram_answer_lists_biggest_first() {
        let partial = PartialMetrics {
            ram_used_bytes: Some(8 * 1024 * 1024 * 1024),
            ram_total_bytes: Some(16 * 1024 * 1024 * 1024),
            processes: vec![
                ProcessInfo { name: "code".into(), count: 3, ram_bytes: 1 << 30, cpu_raw_pct: 0.0 },
                ProcessInfo { name: "chrome".into(), count: 9, ram_bytes: 5 << 30, cpu_raw_pct: 0.0 },
            ],
            ..Default::default()
        };
        let snapshot = snap(partial);
        let result = answer("top_ram", &snapshot, &History::default());
        assert_eq!(result.headline, "ask.ram.top");
        assert_eq!(result.headline_params["name"], "chrome");
        assert_eq!(result.actions, vec!["close_tabs".to_string()]);
    }

    #[test]
    fn temp_answer_without_cpu_sensor_points_to_driver() {
        let snapshot = snap(PartialMetrics::default());
        let result = answer("cpu_temp_up", &snapshot, &History::default());
        assert_eq!(result.headline, "ask.temp.nodata");
        assert!(result.actions.contains(&"enable_driver".to_string()));
    }

    #[test]
    fn game_ready_flags_small_ram() {
        let partial = PartialMetrics {
            cpu_usage_pct: Some(5.0),
            ram_used_bytes: Some(2 << 30),
            ram_total_bytes: Some(4 << 30),
            ..Default::default()
        };
        let snapshot = snap(partial);
        let result = answer("game_ready", &snapshot, &history_of(&snapshot, 10));
        assert_eq!(result.headline, "ask.ready.no");
        assert_eq!(result.level, Level::Danger);
    }

    #[test]
    fn history_is_capped() {
        let mut history = History::default();
        for _ in 0..(HISTORY_CAP + 50) {
            history.push(Sample::default());
        }
        assert_eq!(history.len(), HISTORY_CAP);
    }
}
