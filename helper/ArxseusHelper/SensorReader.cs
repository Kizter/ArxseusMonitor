using System;
using System.Collections.Generic;
using System.Linq;
using LibreHardwareMonitor.Hardware;

namespace ArxseusHelper
{
    internal sealed class StorageReading
    {
        public string Name;
        public float? TempC;
        public List<KeyValuePair<string, float>> Levels = new List<KeyValuePair<string, float>>();
    }

    internal sealed class FanReading
    {
        public string Name;
        public float? Rpm;
    }

    internal sealed class SensorSnapshot
    {
        public bool DriverOk;
        public float? CpuTemp, CpuPower, CpuClock;
        public string GpuName;
        public float? GpuTemp, GpuLoad, GpuPower, GpuClock, GpuFanPct, VramUsedMb, VramTotalMb;
        public float? BoardTemp;
        public List<FanReading> Fans = new List<FanReading>();
        public List<StorageReading> Storage = new List<StorageReading>();
    }

    /// <summary>
    /// Membaca sensor lewat LibreHardwareMonitorLib. Memuat driver kernel saat
    /// Computer.Open(), karena itu helper harus berjalan sebagai administrator.
    /// Setiap nilai yang tidak terbaca tetap null — tidak pernah 0 yang dikarang.
    /// </summary>
    internal sealed class SensorReader : IDisposable
    {
        private readonly Computer computer;

        public SensorReader()
        {
            computer = new Computer
            {
                IsCpuEnabled = true,
                IsGpuEnabled = true,
                IsMotherboardEnabled = true,
                IsStorageEnabled = true,
                IsControllerEnabled = true,
                IsMemoryEnabled = false,
                IsNetworkEnabled = false,
                IsPsuEnabled = false,
                IsBatteryEnabled = false
            };

            try { computer.Open(); }
            catch (Exception) { /* DriverOk ditentukan dari ada-tidaknya suhu CPU di Read() */ }
        }

        private static IEnumerable<IHardware> Flatten(IHardware hardware)
        {
            yield return hardware;
            foreach (IHardware sub in hardware.SubHardware)
                foreach (IHardware inner in Flatten(sub))
                    yield return inner;
        }

        private static float? Pick(IHardware hw, SensorType type, params string[] names)
        {
            foreach (string name in names)
            {
                ISensor sensor = hw.Sensors.FirstOrDefault(s =>
                    s.SensorType == type && s.Name.Equals(name, StringComparison.OrdinalIgnoreCase) && s.Value.HasValue);
                if (sensor != null) return sensor.Value;
            }
            return null;
        }

        /// <summary>
        /// Prioritas suhu CPU: Package / Tctl-Tdie (mewakili chip) → Core Max →
        /// Core Average → core terpanas. Ini yang membuat angkanya sama dengan
        /// HWiNFO/Task Manager, bukan zona termal ACPI.
        /// </summary>
        private static float? CpuTemperature(IHardware cpu)
        {
            float? preferred = Pick(cpu, SensorType.Temperature,
                "CPU Package", "Core (Tctl/Tdie)", "Core (Tdie)", "CPU (Tctl/Tdie)", "Package",
                "Core Max", "Core Average");
            if (preferred.HasValue) return preferred;

            var cores = cpu.Sensors
                .Where(s => s.SensorType == SensorType.Temperature && s.Value.HasValue &&
                            (s.Name.StartsWith("Core #", StringComparison.OrdinalIgnoreCase) ||
                             s.Name.StartsWith("CPU Core", StringComparison.OrdinalIgnoreCase)))
                .Select(s => s.Value.Value)
                .ToList();
            return cores.Count > 0 ? (float?)cores.Max() : null;
        }

        private static float? CpuClock(IHardware cpu)
        {
            var clocks = cpu.Sensors
                .Where(s => s.SensorType == SensorType.Clock && s.Value.HasValue && s.Value.Value > 0 &&
                            s.Name.IndexOf("Core #", StringComparison.OrdinalIgnoreCase) >= 0)
                .Select(s => s.Value.Value)
                .ToList();
            return clocks.Count > 0 ? (float?)clocks.Average() : null;
        }

        public SensorSnapshot Read()
        {
            var snapshot = new SensorSnapshot();

            foreach (IHardware top in computer.Hardware)
            {
                foreach (IHardware hw in Flatten(top)) hw.Update();
            }

            IHardware cpu = computer.Hardware.FirstOrDefault(h => h.HardwareType == HardwareType.Cpu);
            if (cpu != null)
            {
                snapshot.CpuTemp = CpuTemperature(cpu);
                snapshot.CpuPower = Pick(cpu, SensorType.Power, "CPU Package", "Package");
                snapshot.CpuClock = CpuClock(cpu);
            }
            // Driver dianggap berfungsi bila suhu CPU benar-benar terbaca.
            snapshot.DriverOk = snapshot.CpuTemp.HasValue;

            // GPU diskrit lebih diutamakan daripada iGPU.
            IHardware gpu =
                computer.Hardware.FirstOrDefault(h => h.HardwareType == HardwareType.GpuNvidia || h.HardwareType == HardwareType.GpuAmd)
                ?? computer.Hardware.FirstOrDefault(h => h.HardwareType == HardwareType.GpuIntel);
            if (gpu != null)
            {
                snapshot.GpuName = gpu.Name;
                snapshot.GpuTemp = Pick(gpu, SensorType.Temperature, "GPU Core");
                snapshot.GpuLoad = Pick(gpu, SensorType.Load, "GPU Core");
                snapshot.GpuPower = Pick(gpu, SensorType.Power, "GPU Package", "GPU Power");
                snapshot.GpuClock = Pick(gpu, SensorType.Clock, "GPU Core");
                snapshot.VramUsedMb = Pick(gpu, SensorType.SmallData, "GPU Memory Used", "D3D Dedicated Memory Used");
                snapshot.VramTotalMb = Pick(gpu, SensorType.SmallData, "GPU Memory Total", "D3D Dedicated Memory Total");

                ISensor fanControl = gpu.Sensors.FirstOrDefault(s =>
                    (s.SensorType == SensorType.Control || s.SensorType == SensorType.Load) &&
                    s.Name.IndexOf("Fan", StringComparison.OrdinalIgnoreCase) >= 0 && s.Value.HasValue);
                if (fanControl != null) snapshot.GpuFanPct = fanControl.Value;
            }

            foreach (IHardware top in computer.Hardware)
            {
                foreach (IHardware hw in Flatten(top))
                {
                    foreach (ISensor sensor in hw.Sensors)
                    {
                        if (sensor.SensorType == SensorType.Fan)
                            snapshot.Fans.Add(new FanReading { Name = hw.Name + " – " + sensor.Name, Rpm = sensor.Value });

                        if (sensor.SensorType == SensorType.Temperature && !snapshot.BoardTemp.HasValue &&
                            (hw.HardwareType == HardwareType.SuperIO || hw.HardwareType == HardwareType.Motherboard) &&
                            sensor.Value.HasValue &&
                            (sensor.Name.IndexOf("System", StringComparison.OrdinalIgnoreCase) >= 0 ||
                             sensor.Name.IndexOf("Motherboard", StringComparison.OrdinalIgnoreCase) >= 0))
                            snapshot.BoardTemp = sensor.Value;
                    }

                    if (hw.HardwareType == HardwareType.Storage)
                    {
                        var drive = new StorageReading { Name = hw.Name };
                        foreach (ISensor sensor in hw.Sensors)
                        {
                            if (!sensor.Value.HasValue) continue;
                            if (sensor.SensorType == SensorType.Temperature && !drive.TempC.HasValue)
                                drive.TempC = sensor.Value;
                            else if (sensor.SensorType == SensorType.Level)
                                drive.Levels.Add(new KeyValuePair<string, float>(sensor.Name, sensor.Value.Value));
                        }
                        snapshot.Storage.Add(drive);
                    }
                }
            }

            return snapshot;
        }

        public void Dispose()
        {
            try { computer.Close(); } catch (Exception) { }
        }
    }
}
