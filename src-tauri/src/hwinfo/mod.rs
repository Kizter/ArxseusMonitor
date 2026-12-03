//! Pemindaian sesuai permintaan (bukan polling): spesifikasi lengkap, kesehatan
//! penyimpanan, kesehatan baterai, ukuran cache, dan tes kecepatan jaringan.
//!
//! Semua fungsi di sini **blocking** dan hanya dipanggil dari
//! `spawn_blocking` di `runtime.rs`, tidak pernah dari thread UI. Seperti
//! provider sensor, tiap bagian boleh gagal sendiri: galatnya dicatat di
//! `errors`/`notes`, hasil lain tetap dikirim, dan tidak ada angka palsu.

pub mod battery;
pub mod cache;
pub mod netspeed;
pub mod specs;
pub mod storage;

/// Query WMI sekali jalan. Koneksi dibuat di thread pemanggil.
pub(crate) fn wmi_rows<T: serde::de::DeserializeOwned>(
    namespace: &str,
    sql: &str,
) -> Result<Vec<T>, String> {
    let connection =
        wmi::WMIConnection::with_namespace_path(namespace).map_err(|error| error.to_string())?;
    connection.raw_query(sql).map_err(|error| error.to_string())
}

pub(crate) const CIMV2: &str = "ROOT\\CIMV2";
