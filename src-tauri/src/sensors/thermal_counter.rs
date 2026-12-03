//! Suhu zona termal dari counter Windows "Thermal Zone Information".
//!
//! Berbeda dengan `MSAcpi_ThermalZoneTemperature` (WMI, sering `0x80041003` tanpa
//! admin), counter kinerja ini bisa dibaca pengguna biasa di banyak perangkat
//! Windows 10/11. Ini jalur **tanpa admin** untuk memperbaiki "suhu CPU tidak
//! terdeteksi" (D31). Batasannya jujur: yang dibaca adalah zona termal ACPI —
//! perkiraan suhu paket/chassis, bukan suhu per-core. UI menandainya
//! "perkiraan". Suhu core asli hanya dari helper ber-driver.
//!
//! Pembacaan WMI-nya sendiri berjalan di thread latar `perf_worker`; provider
//! ini hanya menyalin nilai terakhir, jadi tidak pernah melewati anggaran 300 ms.

use crate::sensors::perf_worker::{self, PerfShared};
use crate::sensors::{PartialMetrics, SensorError, SensorProvider, SensorResult, TempSource};
use std::sync::{Arc, Mutex};

pub struct ThermalCounterProvider {
    shared: Arc<Mutex<PerfShared>>,
}

impl ThermalCounterProvider {
    pub fn new() -> Self {
        Self {
            shared: perf_worker::shared(),
        }
    }
}

impl Default for ThermalCounterProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SensorProvider for ThermalCounterProvider {
    fn name(&self) -> &'static str {
        "thermal_counter"
    }

    fn read(&mut self) -> SensorResult {
        let celsius = self
            .shared
            .lock()
            .map_err(|_| SensorError::Unavailable("state kinerja terkunci".into()))?
            .thermal_c;

        match celsius {
            Some(value) => Ok(PartialMetrics {
                cpu_temp_c: Some(value),
                cpu_temp_source: Some(TempSource::Counter),
                ..Default::default()
            }),
            None => Err(SensorError::Unavailable(
                "counter Thermal Zone Information tidak tersedia di perangkat ini".into(),
            )),
        }
    }
}
