using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Threading;

namespace ArxseusHelper
{
    /// <summary>
    /// Helper ber-driver untuk ArxseusMonitor.
    ///
    /// Dijalankan aplikasi utama dengan:  ArxseusHelper.exe --out &lt;helper.json&gt; --parent &lt;pid&gt;
    /// Menulis &lt;helper.json&gt; tiap detik (sensor LibreHardwareMonitor + FPS ETW) dan
    /// berhenti bila (a) proses induk keluar, atau (b) berkas &lt;helper.json&gt;.stop muncul.
    /// Tidak membuka soket jaringan apa pun.
    /// </summary>
    internal static class Program
    {
        private const string MutexName = "Global\\ArxseusMonitorHelper";
        private const int KeepSeconds = 15;

        private static int Main(string[] args)
        {
            string outPath = null;
            int parentPid = 0;
            for (int i = 0; i < args.Length - 1; i++)
            {
                if (args[i] == "--out") outPath = args[i + 1];
                else if (args[i] == "--parent") int.TryParse(args[i + 1], out parentPid);
            }
            if (string.IsNullOrEmpty(outPath)) return 2;

            bool createdNew;
            using (new Mutex(true, MutexName, out createdNew))
            {
                if (!createdNew) return 0; // sudah ada helper lain yang berjalan

                string directory = Path.GetDirectoryName(outPath);
                if (!string.IsNullOrEmpty(directory)) Directory.CreateDirectory(directory);
                string stopFile = outPath + ".stop";

                Process parent = null;
                if (parentPid > 0)
                {
                    try { parent = Process.GetProcessById(parentPid); }
                    catch (Exception) { return 0; } // induk sudah tidak ada
                }

                Run(outPath, stopFile, parent);

                try { File.Delete(outPath); } catch (Exception) { }
                try { File.Delete(stopFile); } catch (Exception) { }
            }
            return 0;
        }

        private static void Run(string outPath, string stopFile, Process parent)
        {
            var recent = new List<FpsSecond>();
            FpsSecond latest = null;

            using (var sensors = new SensorReader())
            using (var fps = new FpsMonitor())
            {
                fps.Start();

                while (true)
                {
                    if (File.Exists(stopFile)) break;
                    try { if (parent != null && parent.HasExited) break; } catch (Exception) { break; }

                    SensorSnapshot snapshot;
                    try { snapshot = sensors.Read(); }
                    catch (Exception) { snapshot = new SensorSnapshot(); }

                    FpsSecond second = fps.Collect();
                    if (second != null)
                    {
                        latest = second;
                        recent.Add(second);
                        while (recent.Count > KeepSeconds) recent.RemoveAt(0);
                    }
                    // FPS "live" hanya bila datanya segar; kalau game berhenti, kembali null.
                    bool fresh = latest != null &&
                                 DateTimeOffset.UtcNow.ToUnixTimeSeconds() - latest.T <= 2;

                    try
                    {
                        Json.WriteAtomic(outPath, Serialize(snapshot, fresh ? latest : null, recent, fps));
                    }
                    catch (Exception) { /* disk penuh / berkas terkunci: coba lagi detik depan */ }

                    Thread.Sleep(1000);
                }
            }
        }

        private static string Serialize(SensorSnapshot s, FpsSecond live, List<FpsSecond> recent, FpsMonitor fps)
        {
            var j = new Json();
            j.BeginObject();
            j.Prop("version", 1);
            j.Prop("updatedAt", DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
            j.Prop("driverOk", s.DriverOk);

            j.Key("cpu").BeginObject();
            j.Prop("tempC", s.CpuTemp);
            j.Prop("powerW", s.CpuPower);
            j.Prop("clockMhz", s.CpuClock);
            j.EndObject();

            j.Key("gpu").BeginObject();
            j.Prop("name", s.GpuName);
            j.Prop("tempC", s.GpuTemp);
            j.Prop("loadPct", s.GpuLoad);
            j.Prop("powerW", s.GpuPower);
            j.Prop("clockMhz", s.GpuClock);
            j.Prop("fanPct", s.GpuFanPct);
            j.Prop("vramUsedMb", s.VramUsedMb);
            j.Prop("vramTotalMb", s.VramTotalMb);
            j.EndObject();

            j.Key("fans").BeginArray();
            foreach (FanReading fan in s.Fans)
            {
                j.BeginObject();
                j.Prop("name", fan.Name);
                j.Prop("rpm", fan.Rpm);
                j.EndObject();
            }
            j.EndArray();

            j.Prop("boardTempC", s.BoardTemp);

            j.Key("storage").BeginArray();
            foreach (StorageReading drive in s.Storage)
            {
                j.BeginObject();
                j.Prop("name", drive.Name);
                j.Prop("tempC", drive.TempC);
                j.Key("levels").BeginArray();
                foreach (KeyValuePair<string, float> level in drive.Levels)
                {
                    j.BeginObject();
                    j.Prop("name", level.Key);
                    j.Prop("value", level.Value);
                    j.EndObject();
                }
                j.EndArray();
                j.EndObject();
            }
            j.EndArray();

            if (live != null)
            {
                j.Key("fps").BeginObject();
                j.Prop("process", live.Process);
                j.Prop("fps", live.Fps);
                j.Prop("frameMsAvg", live.AvgMs);
                j.Prop("frameMsP99", live.P99Ms);
                j.EndObject();
            }

            j.Key("fpsSeconds").BeginArray();
            foreach (FpsSecond item in recent)
            {
                j.BeginObject();
                j.Prop("t", item.T);
                j.Prop("fps", item.Fps);
                j.Prop("frames", item.Frames);
                j.Prop("p99Ms", item.P99Ms);
                j.Prop("maxMs", item.MaxMs);
                j.Prop("process", item.Process);
                j.EndObject();
            }
            j.EndArray();

            j.Prop("fpsEnabled", fps.Enabled);
            j.Prop("fpsError", fps.Error);
            j.EndObject();
            return j.ToString();
        }
    }
}
