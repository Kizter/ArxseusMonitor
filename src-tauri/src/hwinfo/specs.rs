//! Spesifikasi hardware lengkap lewat WMI (tanpa admin).
//!
//! Nomor seri sengaja **tidak** diambil: spesifikasi ini ditampilkan dan bisa
//! disalin pengguna ke forum/penjual, dan nomor seri bersifat identitas.

use super::{wmi_rows, CIMV2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Specs {
    pub system: SystemSpec,
    pub os: OsSpec,
    pub cpu: Vec<CpuSpec>,
    pub board: BoardSpec,
    pub bios: BiosSpec,
    pub memory: MemorySpec,
    pub gpus: Vec<GpuSpec>,
    pub disks: Vec<DiskSpec>,
    pub network: Vec<NicSpec>,
    /// Bagian yang gagal dibaca (teks teknis, untuk laporan bug).
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSpec {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub system_type: Option<String>,
    /// "desktop" | "laptop" | "other"
    pub form: Option<&'static str>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OsSpec {
    pub name: Option<String>,
    pub version: Option<String>,
    pub build: Option<String>,
    pub architecture: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuSpec {
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub cores: Option<u32>,
    pub threads: Option<u32>,
    pub max_clock_mhz: Option<u32>,
    pub l2_cache_kb: Option<u32>,
    pub l3_cache_kb: Option<u32>,
    pub socket: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSpec {
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiosSpec {
    pub vendor: Option<String>,
    pub version: Option<String>,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryModule {
    pub slot: Option<String>,
    pub capacity_bytes: Option<u64>,
    pub speed_mhz: Option<u32>,
    pub kind: Option<&'static str>,
    pub form_factor: Option<&'static str>,
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySpec {
    pub total_bytes: Option<u64>,
    pub modules: Vec<MemoryModule>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuSpec {
    pub name: Option<String>,
    /// `AdapterRAM` WMI dibatasi 4 GB (uint32); UI memakai VRAM NVML bila ada.
    pub vram_bytes_reported: Option<u64>,
    pub driver_version: Option<String>,
    pub resolution: Option<String>,
    pub refresh_hz: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSpec {
    pub model: Option<String>,
    pub size_bytes: Option<u64>,
    pub interface: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NicSpec {
    pub name: Option<String>,
    pub connection: Option<String>,
    pub speed_mbps: Option<u64>,
}

// ------------------------------------------------------------------ baris WMI

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ComputerRow {
    manufacturer: Option<String>,
    model: Option<String>,
    system_type: Option<String>,
    total_physical_memory: Option<u64>,
    #[serde(rename = "PCSystemType")]
    pc_system_type: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OsRow {
    caption: Option<String>,
    version: Option<String>,
    build_number: Option<String>,
    #[serde(rename = "OSArchitecture")]
    os_architecture: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CpuRow {
    name: Option<String>,
    manufacturer: Option<String>,
    number_of_cores: Option<u32>,
    number_of_logical_processors: Option<u32>,
    max_clock_speed: Option<u32>,
    l2_cache_size: Option<u32>,
    l3_cache_size: Option<u32>,
    socket_designation: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BoardRow {
    manufacturer: Option<String>,
    product: Option<String>,
    version: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BiosRow {
    manufacturer: Option<String>,
    #[serde(rename = "SMBIOSBIOSVersion")]
    smbios_bios_version: Option<String>,
    release_date: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MemoryRow {
    capacity: Option<u64>,
    speed: Option<u32>,
    configured_clock_speed: Option<u32>,
    manufacturer: Option<String>,
    part_number: Option<String>,
    #[serde(rename = "SMBIOSMemoryType")]
    smbios_memory_type: Option<u16>,
    form_factor: Option<u16>,
    device_locator: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VideoRow {
    name: Option<String>,
    #[serde(rename = "AdapterRAM")]
    adapter_ram: Option<u32>,
    driver_version: Option<String>,
    current_horizontal_resolution: Option<u32>,
    current_vertical_resolution: Option<u32>,
    current_refresh_rate: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DiskRow {
    model: Option<String>,
    size: Option<u64>,
    interface_type: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct NicRow {
    name: Option<String>,
    #[serde(rename = "NetConnectionID")]
    net_connection_id: Option<String>,
    speed: Option<u64>,
}

// ------------------------------------------------------------------- logika

fn clean(text: Option<String>) -> Option<String> {
    text.map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("to be filled by o.e.m."))
}

/// Kode SMBIOS tipe memori → nama jenis.
pub fn memory_kind(code: u16) -> Option<&'static str> {
    match code {
        20 => Some("DDR"),
        21 => Some("DDR2"),
        24 => Some("DDR3"),
        26 => Some("DDR4"),
        27 => Some("LPDDR"),
        28 => Some("LPDDR2"),
        29 => Some("LPDDR3"),
        30 => Some("LPDDR4"),
        34 => Some("DDR5"),
        35 => Some("LPDDR5"),
        _ => None,
    }
}

pub fn form_factor_name(code: u16) -> Option<&'static str> {
    match code {
        8 => Some("DIMM"),
        12 => Some("SODIMM"),
        _ => None,
    }
}

/// `20240115000000.000000+000` → `2024-01-15`.
pub fn format_wmi_date(raw: &str) -> Option<String> {
    let digits: String = raw.chars().take(8).collect();
    (digits.len() == 8 && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| format!("{}-{}-{}", &digits[0..4], &digits[4..6], &digits[6..8]))
}

fn form_of(code: Option<u16>) -> Option<&'static str> {
    match code? {
        1 => Some("desktop"),
        2 => Some("laptop"),
        _ => Some("other"),
    }
}

/// Kumpulkan semua spesifikasi. Blocking; panggil dari `spawn_blocking`.
pub fn collect() -> Specs {
    let mut specs = Specs::default();

    match wmi_rows::<ComputerRow>(CIMV2, "SELECT * FROM Win32_ComputerSystem") {
        Ok(rows) => {
            if let Some(row) = rows.into_iter().next() {
                specs.system = SystemSpec {
                    manufacturer: clean(row.manufacturer),
                    model: clean(row.model),
                    system_type: clean(row.system_type),
                    form: form_of(row.pc_system_type),
                };
                specs.memory.total_bytes = row.total_physical_memory;
            }
        }
        Err(error) => specs.errors.push(format!("ComputerSystem: {error}")),
    }

    match wmi_rows::<OsRow>(CIMV2, "SELECT * FROM Win32_OperatingSystem") {
        Ok(rows) => {
            if let Some(row) = rows.into_iter().next() {
                specs.os = OsSpec {
                    name: clean(row.caption),
                    version: clean(row.version),
                    build: clean(row.build_number),
                    architecture: clean(row.os_architecture),
                };
            }
        }
        Err(error) => specs.errors.push(format!("OperatingSystem: {error}")),
    }

    match wmi_rows::<CpuRow>(CIMV2, "SELECT * FROM Win32_Processor") {
        Ok(rows) => {
            specs.cpu = rows
                .into_iter()
                .map(|row| CpuSpec {
                    name: clean(row.name),
                    manufacturer: clean(row.manufacturer),
                    cores: row.number_of_cores,
                    threads: row.number_of_logical_processors,
                    max_clock_mhz: row.max_clock_speed,
                    l2_cache_kb: row.l2_cache_size.filter(|kb| *kb > 0),
                    l3_cache_kb: row.l3_cache_size.filter(|kb| *kb > 0),
                    socket: clean(row.socket_designation),
                })
                .collect();
        }
        Err(error) => specs.errors.push(format!("Processor: {error}")),
    }

    match wmi_rows::<BoardRow>(CIMV2, "SELECT * FROM Win32_BaseBoard") {
        Ok(rows) => {
            if let Some(row) = rows.into_iter().next() {
                specs.board = BoardSpec {
                    manufacturer: clean(row.manufacturer),
                    product: clean(row.product),
                    version: clean(row.version),
                };
            }
        }
        Err(error) => specs.errors.push(format!("BaseBoard: {error}")),
    }

    match wmi_rows::<BiosRow>(CIMV2, "SELECT * FROM Win32_BIOS") {
        Ok(rows) => {
            if let Some(row) = rows.into_iter().next() {
                specs.bios = BiosSpec {
                    vendor: clean(row.manufacturer),
                    version: clean(row.smbios_bios_version),
                    date: row.release_date.as_deref().and_then(format_wmi_date),
                };
            }
        }
        Err(error) => specs.errors.push(format!("BIOS: {error}")),
    }

    match wmi_rows::<MemoryRow>(CIMV2, "SELECT * FROM Win32_PhysicalMemory") {
        Ok(rows) => {
            specs.memory.modules = rows
                .into_iter()
                .map(|row| MemoryModule {
                    slot: clean(row.device_locator),
                    capacity_bytes: row.capacity,
                    speed_mhz: row
                        .configured_clock_speed
                        .filter(|mhz| *mhz > 0)
                        .or(row.speed),
                    kind: row.smbios_memory_type.and_then(memory_kind),
                    form_factor: row.form_factor.and_then(form_factor_name),
                    manufacturer: clean(row.manufacturer),
                    part_number: clean(row.part_number),
                })
                .collect();
        }
        Err(error) => specs.errors.push(format!("PhysicalMemory: {error}")),
    }

    match wmi_rows::<VideoRow>(CIMV2, "SELECT * FROM Win32_VideoController") {
        Ok(rows) => {
            specs.gpus = rows
                .into_iter()
                .map(|row| {
                    let resolution = match (
                        row.current_horizontal_resolution,
                        row.current_vertical_resolution,
                    ) {
                        (Some(w), Some(h)) if w > 0 && h > 0 => Some(format!("{w}×{h}")),
                        _ => None,
                    };
                    GpuSpec {
                        name: clean(row.name),
                        vram_bytes_reported: row.adapter_ram.map(u64::from).filter(|b| *b > 0),
                        driver_version: clean(row.driver_version),
                        resolution,
                        refresh_hz: row.current_refresh_rate.filter(|hz| *hz > 1),
                    }
                })
                .collect();
        }
        Err(error) => specs.errors.push(format!("VideoController: {error}")),
    }

    match wmi_rows::<DiskRow>(CIMV2, "SELECT * FROM Win32_DiskDrive") {
        Ok(rows) => {
            specs.disks = rows
                .into_iter()
                .map(|row| DiskSpec {
                    model: clean(row.model),
                    size_bytes: row.size,
                    interface: clean(row.interface_type),
                })
                .collect();
        }
        Err(error) => specs.errors.push(format!("DiskDrive: {error}")),
    }

    match wmi_rows::<NicRow>(
        CIMV2,
        "SELECT Name, NetConnectionID, Speed FROM Win32_NetworkAdapter WHERE PhysicalAdapter=TRUE",
    ) {
        Ok(rows) => {
            specs.network = rows
                .into_iter()
                .map(|row| NicSpec {
                    name: clean(row.name),
                    connection: clean(row.net_connection_id),
                    speed_mbps: row.speed.map(|bps| bps / 1_000_000).filter(|m| *m > 0),
                })
                .collect();
        }
        Err(error) => specs.errors.push(format!("NetworkAdapter: {error}")),
    }

    specs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_memory_types() {
        assert_eq!(memory_kind(26), Some("DDR4"));
        assert_eq!(memory_kind(34), Some("DDR5"));
        assert_eq!(memory_kind(0), None);
    }

    #[test]
    fn formats_wmi_dates() {
        assert_eq!(
            format_wmi_date("20240115000000.000000+000").as_deref(),
            Some("2024-01-15")
        );
        assert_eq!(format_wmi_date("bukan tanggal"), None);
    }

    #[test]
    fn drops_oem_placeholders() {
        assert_eq!(clean(Some("To Be Filled By O.E.M.".into())), None);
        assert_eq!(clean(Some("  ASUS ".into())).as_deref(), Some("ASUS"));
    }
}
