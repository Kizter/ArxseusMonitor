//! Suhu, beban, VRAM, daya, clock, dan kipas GPU lewat NVML (hanya mesin NVIDIA).
//!
//! NVML tidak butuh admin dan tidak butuh driver kita sendiri; DLL-nya datang
//! bersama driver NVIDIA. Di mesin non-NVIDIA, `NVML::init` gagal dan provider
//! ini melaporkan "tidak tersedia". Tiap pembacaan tambahan boleh gagal sendiri
//! (mis. kipas pada GPU laptop): field-nya `None`, bukan nol.

use crate::sensors::{PartialMetrics, SensorError, SensorProvider, SensorResult};
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};

pub struct NvmlProvider {
    nvml: Option<Nvml>,
}

impl NvmlProvider {
    pub fn new() -> Self {
        Self {
            nvml: Nvml::init().ok(),
        }
    }
}

impl Default for NvmlProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SensorProvider for NvmlProvider {
    fn name(&self) -> &'static str {
        "nvml"
    }

    fn read(&mut self) -> SensorResult {
        let nvml = self.nvml.as_ref().ok_or_else(|| {
            SensorError::Unavailable("NVML tidak tersedia (tidak ada GPU NVIDIA / driver)".into())
        })?;

        let device = nvml.device_by_index(0)?;
        let name = device.name().ok();
        let temperature = device
            .temperature(TemperatureSensor::Gpu)
            .ok()
            .map(|t| t as f32);

        if name.is_none() && temperature.is_none() {
            return Err(SensorError::Unavailable(
                "GPU NVIDIA terdeteksi, tetapi nama/suhu tidak terbaca".into(),
            ));
        }

        let load = device.utilization_rates().ok().map(|u| u.gpu as f32);
        let memory = device.memory_info().ok();
        // NVML melaporkan daya dalam miliwatt.
        let power_w = device.power_usage().ok().map(|mw| mw as f32 / 1000.0);
        let clock_mhz = device
            .clock_info(Clock::Graphics)
            .ok()
            .map(|mhz| mhz as f32);
        let fan_pct = device.fan_speed(0).ok().map(|pct| pct as f32);

        Ok(PartialMetrics {
            gpu_name: name,
            gpu_temp_c: temperature,
            gpu_load_pct: load,
            gpu_vram_used_bytes: memory.as_ref().map(|m| m.used),
            gpu_vram_total_bytes: memory.as_ref().map(|m| m.total),
            gpu_power_w: power_w,
            gpu_clock_mhz: clock_mhz,
            gpu_fan_pct: fan_pct,
            ..Default::default()
        })
    }
}
