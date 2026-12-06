//! Laporan cache: cache CPU, cache RAM (standby), dan folder cache di disk.
//!
//! Aplikasi hanya **mengukur** dan membuka folder di Explorer; tidak menghapus
//! apa pun (D36). Menghapus berkas pengguna bukan tugas monitor, dan salah
//! hapus tidak bisa dibatalkan.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const MAX_ENTRIES: u64 = 400_000;
const TIME_BUDGET: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheFolder {
    /// Kunci i18n + kunci untuk `open_cache_folder`.
    pub key: &'static str,
    pub path: String,
    pub exists: bool,
    pub bytes: u64,
    pub files: u64,
    /// Pemindaian dihentikan oleh batas waktu/jumlah; angka adalah batas bawah.
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheReport {
    pub folders: Vec<CacheFolder>,
    pub total_bytes: u64,
}

struct Target {
    key: &'static str,
    path: PathBuf,
    /// Hanya hitung berkas dengan awalan ini (thumbcache_*.db di folder Explorer).
    prefix: Option<&'static str>,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn targets() -> Vec<Target> {
    let local = env_path("LOCALAPPDATA");
    let windows = env_path("SystemRoot").unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    let mut list = Vec::new();

    if let Some(temp) = env_path("TEMP") {
        list.push(Target {
            key: "userTemp",
            path: temp,
            prefix: None,
        });
    }
    list.push(Target {
        key: "windowsTemp",
        path: windows.join("Temp"),
        prefix: None,
    });
    list.push(Target {
        key: "windowsUpdate",
        path: windows.join("SoftwareDistribution").join("Download"),
        prefix: None,
    });

    if let Some(local) = local {
        let ms = local.join("Microsoft").join("Windows");
        list.push(Target {
            key: "inetCache",
            path: ms.join("INetCache"),
            prefix: None,
        });
        list.push(Target {
            key: "thumbnails",
            path: ms.join("Explorer"),
            prefix: Some("thumbcache_"),
        });
        list.push(Target {
            key: "shaderD3d",
            path: local.join("D3DSCache"),
            prefix: None,
        });
        list.push(Target {
            key: "shaderNvidia",
            path: local.join("NVIDIA").join("DXCache"),
            prefix: None,
        });
        list.push(Target {
            key: "shaderAmd",
            path: local.join("AMD").join("DxCache"),
            prefix: None,
        });
        list.push(Target {
            key: "chrome",
            path: local
                .join("Google")
                .join("Chrome")
                .join("User Data")
                .join("Default")
                .join("Cache"),
            prefix: None,
        });
        list.push(Target {
            key: "edge",
            path: local
                .join("Microsoft")
                .join("Edge")
                .join("User Data")
                .join("Default")
                .join("Cache"),
            prefix: None,
        });
    }

    list
}

/// Jalan iteratif (tanpa rekursi) supaya folder dalam tidak menumpuk stack.
fn measure(
    root: &Path,
    prefix: Option<&str>,
    started: Instant,
    budget: &mut u64,
) -> (u64, u64, bool) {
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            if *budget == 0 || started.elapsed() > TIME_BUDGET {
                return (bytes, files, true);
            }
            *budget -= 1;

            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                // Folder dengan prefix hanya dipindai di tingkat atas.
                if prefix.is_none() {
                    stack.push(entry.path());
                }
            } else {
                let counted = match prefix {
                    Some(prefix) => entry.file_name().to_string_lossy().starts_with(prefix),
                    None => true,
                };
                if counted {
                    bytes = bytes.saturating_add(meta.len());
                    files += 1;
                }
            }
        }
    }

    (bytes, files, false)
}

/// Ukur semua folder cache yang dikenal. Blocking.
pub fn report() -> CacheReport {
    let started = Instant::now();
    let mut budget = MAX_ENTRIES;
    let mut folders = Vec::new();

    for target in targets() {
        let exists = target.path.is_dir();
        let (bytes, files, truncated) = if exists {
            measure(&target.path, target.prefix, started, &mut budget)
        } else {
            (0, 0, false)
        };

        folders.push(CacheFolder {
            key: target.key,
            path: target.path.to_string_lossy().to_string(),
            exists,
            bytes,
            files,
            truncated,
        });
    }

    let total_bytes = folders
        .iter()
        .fold(0u64, |sum, f| sum.saturating_add(f.bytes));
    CacheReport {
        folders,
        total_bytes,
    }
}

/// Buka folder cache di Explorer. Hanya kunci yang dikenal yang diterima, jadi
/// frontend tidak bisa menyuruh aplikasi membuka jalur sembarang.
pub fn open_folder(key: &str) -> Result<(), String> {
    let target = targets()
        .into_iter()
        .find(|target| target.key == key)
        .ok_or_else(|| format!("folder cache tidak dikenal: {key}"))?;

    if !target.path.is_dir() {
        return Err("folder tidak ada".to_string());
    }

    Command::new("explorer.exe")
        .arg(&target.path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn measures_nested_files() {
        let dir = std::env::temp_dir().join(format!("arxseus-cache-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).expect("buat folder");
        fs::write(dir.join("a.bin"), vec![0u8; 100]).expect("tulis");
        fs::write(dir.join("sub").join("b.bin"), vec![0u8; 50]).expect("tulis");

        let mut budget = 1000;
        let (bytes, files, truncated) = measure(&dir, None, Instant::now(), &mut budget);
        assert_eq!((bytes, files, truncated), (150, 2, false));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prefix_filter_counts_only_matching_files() {
        let dir = std::env::temp_dir().join(format!("arxseus-cache-prefix-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("buat folder");
        fs::write(dir.join("thumbcache_32.db"), vec![0u8; 10]).expect("tulis");
        fs::write(dir.join("other.dat"), vec![0u8; 99]).expect("tulis");

        let mut budget = 1000;
        let (bytes, files, _) = measure(&dir, Some("thumbcache_"), Instant::now(), &mut budget);
        assert_eq!((bytes, files), (10, 1));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_key_is_rejected() {
        assert!(open_folder("../../Windows").is_err());
    }
}
