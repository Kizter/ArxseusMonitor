//! Tes kecepatan jaringan, hanya saat pengguna menekan tombolnya (D32).
//!
//! Kode aplikasi **tidak** membuka koneksi sendiri (NFR "0 request" tetap
//! berlaku untuk backend dan frontend). Tes dijalankan oleh `curl.exe` bawaan
//! Windows 10/11 sebagai proses anak, dan hasilnya dibaca dari `-w`. Dengan cara
//! ini tidak ada dependensi TLS/HTTP baru di binary (< 15 MB tetap aman), dan
//! koneksinya terlihat jelas di Resource Monitor sebagai `curl.exe`.
//!
//! Server: `speed.cloudflare.com` (`__down`, `__up`). Pemakaian data ±25 MB
//! unduh + ±10 MB unggah per tes.

use crate::monitor::model::now_ms;
use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;

const HOST: &str = "speed.cloudflare.com";
const DOWNLOAD_BYTES: u64 = 25_000_000;
const UPLOAD_BYTES: usize = 10_000_000;
const PINGS: usize = 6;
const MAX_SECONDS: &str = "15";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedResult {
    pub at: u64,
    pub server: &'static str,
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    /// Kunci galat bila ada bagian yang gagal: `no_curl`, `offline`.
    pub error: Option<&'static str>,
}

#[cfg(windows)]
fn silent(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000)
}

#[cfg(not(windows))]
fn silent(command: &mut Command) -> &mut Command {
    command
}

#[cfg(windows)]
const NULL_DEVICE: &str = "NUL";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";

/// Jalankan curl dan kembalikan keluaran `-w` (dipisah `|`). `None` bila curl
/// tidak ada, jaringan gagal, atau keluarannya tidak terbaca.
fn curl(args: &[&str], format: &str) -> Result<Vec<f64>, &'static str> {
    let mut command = Command::new("curl.exe");
    command
        .args([
            "-s",
            "-o",
            NULL_DEVICE,
            "--max-time",
            MAX_SECONDS,
            "-w",
            format,
        ])
        .args(args);
    silent(&mut command);

    let output = command.output().map_err(|_| "no_curl")?;
    if !output.status.success() && output.stdout.is_empty() {
        return Err("offline");
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let values: Vec<f64> = text
        .trim()
        .split('|')
        .filter_map(|part| part.trim().parse::<f64>().ok())
        .collect();

    if values.is_empty() {
        Err("offline")
    } else {
        Ok(values)
    }
}

/// Byte/detik → megabit/detik.
pub fn mbps(bytes_per_second: f64) -> Option<f64> {
    (bytes_per_second.is_finite() && bytes_per_second > 0.0)
        .then(|| (bytes_per_second * 8.0 / 1_000_000.0 * 10.0).round() / 10.0)
}

/// Rata-rata selisih mutlak antar sampel berurutan (definisi jitter RFC 3550).
pub fn jitter(samples: &[f64]) -> Option<f64> {
    if samples.len() < 2 {
        return None;
    }
    let total: f64 = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .sum();
    Some(total / (samples.len() - 1) as f64)
}

fn upload_file() -> Result<PathBuf, std::io::Error> {
    let path = std::env::temp_dir().join(format!("arxseus-upload-{}.bin", std::process::id()));
    std::fs::write(&path, vec![0u8; UPLOAD_BYTES])?;
    Ok(path)
}

/// Jalankan tes lengkap. `progress` dipanggil dengan "latency"/"download"/"upload".
/// Blocking (±20–40 detik); panggil dari `spawn_blocking`.
pub fn run(progress: impl Fn(&'static str)) -> SpeedResult {
    let mut result = SpeedResult {
        at: now_ms(),
        server: HOST,
        latency_ms: None,
        jitter_ms: None,
        download_mbps: None,
        upload_mbps: None,
        error: None,
    };

    progress("latency");
    let ping_url = format!("https://{HOST}/__down?bytes=0");
    let mut pings: Vec<f64> = Vec::new();
    for _ in 0..PINGS {
        match curl(&[ping_url.as_str()], "%{time_connect}") {
            // `time_connect` = waktu jabat tangan TCP ≈ satu RTT, dalam detik.
            Ok(values) => {
                if let Some(seconds) = values.first().copied().filter(|s| *s > 0.0) {
                    pings.push(seconds * 1000.0);
                }
            }
            Err(error) => {
                result.error = Some(error);
                return result;
            }
        }
    }
    if !pings.is_empty() {
        let best = pings.iter().copied().fold(f64::INFINITY, f64::min);
        result.latency_ms = Some((best * 10.0).round() / 10.0);
        result.jitter_ms = jitter(&pings).map(|value| (value * 10.0).round() / 10.0);
    }

    progress("download");
    let down_url = format!("https://{HOST}/__down?bytes={DOWNLOAD_BYTES}");
    if let Ok(values) = curl(&[down_url.as_str()], "%{speed_download}") {
        result.download_mbps = values.first().copied().and_then(mbps);
    }

    progress("upload");
    if let Ok(path) = upload_file() {
        let up_url = format!("https://{HOST}/__up");
        let file_arg = format!("@{}", path.to_string_lossy());
        if let Ok(values) = curl(
            &["--data-binary", file_arg.as_str(), up_url.as_str()],
            "%{speed_upload}",
        ) {
            result.upload_mbps = values.first().copied().and_then(mbps);
        }
        let _ = std::fs::remove_file(path);
    }

    if result.download_mbps.is_none() && result.upload_mbps.is_none() {
        result.error = Some("offline");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bytes_per_second_to_megabits() {
        assert_eq!(mbps(12_500_000.0), Some(100.0));
        assert_eq!(mbps(0.0), None);
        assert_eq!(mbps(f64::NAN), None);
    }

    #[test]
    fn jitter_is_mean_absolute_difference() {
        assert_eq!(jitter(&[10.0, 12.0, 11.0]), Some(1.5));
        assert_eq!(jitter(&[10.0]), None);
    }
}
