using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Diagnostics.Tracing;
using Microsoft.Diagnostics.Tracing.Session;

namespace ArxseusHelper
{
    internal sealed class FpsSecond
    {
        public long T;            // detik sejak epoch (UTC)
        public double Fps;
        public int Frames;
        public double AvgMs, P99Ms, MaxMs;
        public string Process;
    }

    /// <summary>
    /// FPS dari event Present lewat ETW (Microsoft-Windows-DXGI id 42 dan
    /// Microsoft-Windows-D3D9 id 1), tanpa menyuntik DLL ke game — jadi aman untuk
    /// game dengan anti-cheat. Batasan: game Vulkan/OpenGL murni yang tidak lewat
    /// DXGI tidak terhitung. Sesi ETW butuh administrator.
    /// </summary>
    internal sealed class FpsMonitor : IDisposable
    {
        private static readonly Guid Dxgi = new Guid("CA11C036-0102-4A2D-A6AD-F03CFED5D3C9");
        private static readonly Guid D3D9 = new Guid("783ACA0A-790E-4D7F-8451-AA850511C6B9");

        [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);

        private readonly object gate = new object();
        private Dictionary<int, List<double>> frames = new Dictionary<int, List<double>>();
        private readonly Dictionary<int, double> lastTimestamp = new Dictionary<int, double>();
        private readonly Dictionary<int, string> names = new Dictionary<int, string>();
        private readonly Stopwatch clock = Stopwatch.StartNew();
        private double lastCollectMs;
        private readonly int ownPid = Process.GetCurrentProcess().Id;

        private TraceEventSession session;
        private Thread thread;

        public bool Enabled { get; private set; }
        public string Error { get; private set; }

        public void Start()
        {
            try
            {
                session = new TraceEventSession("ArxseusMonitorFps") { StopOnDispose = true };
                session.EnableProvider(Dxgi, TraceEventLevel.Informational, ulong.MaxValue);
                session.EnableProvider(D3D9, TraceEventLevel.Informational, ulong.MaxValue);
                session.Source.AllEvents += OnEvent;

                thread = new Thread(() =>
                {
                    try { session.Source.Process(); }
                    catch (Exception ex) { Error = ex.Message; Enabled = false; }
                })
                { IsBackground = true, Name = "etw-fps" };
                thread.Start();
                Enabled = true;
            }
            catch (Exception ex)
            {
                Error = ex.Message;
                Enabled = false;
            }
        }

        private void OnEvent(TraceEvent e)
        {
            bool present = (e.ProviderGuid == Dxgi && (int)e.ID == 42) ||
                           (e.ProviderGuid == D3D9 && (int)e.ID == 1);
            if (!present) return;

            lock (gate)
            {
                List<double> list;
                if (!frames.TryGetValue(e.ProcessID, out list))
                {
                    list = new List<double>();
                    frames[e.ProcessID] = list;
                }
                list.Add(e.TimeStampRelativeMSec);
            }
        }

        private static int ForegroundPid()
        {
            uint pid;
            GetWindowThreadProcessId(GetForegroundWindow(), out pid);
            return (int)pid;
        }

        private string NameOf(int pid)
        {
            string name;
            if (names.TryGetValue(pid, out name)) return name;
            try { name = Process.GetProcessById(pid).ProcessName + ".exe"; }
            catch (Exception) { name = "pid " + pid; }
            names[pid] = name;
            return name;
        }

        private static double Percentile(List<double> sorted, double p)
        {
            if (sorted.Count == 0) return 0;
            int index = (int)Math.Ceiling(p * sorted.Count) - 1;
            return sorted[Math.Max(0, Math.Min(sorted.Count - 1, index))];
        }

        /// <summary>
        /// Ringkas event sejak panggilan terakhir menjadi satu "detik" FPS untuk satu
        /// proses: proses terdepan bila ia menggambar, jika tidak yang paling aktif.
        /// Mengembalikan null bila tidak ada yang cukup aktif (bukan 0 FPS karangan).
        /// </summary>
        public FpsSecond Collect()
        {
            Dictionary<int, List<double>> batch;
            lock (gate)
            {
                batch = frames;
                frames = new Dictionary<int, List<double>>();
            }

            double nowMs = clock.Elapsed.TotalMilliseconds;
            double seconds = Math.Max(0.25, (nowMs - lastCollectMs) / 1000.0);
            lastCollectMs = nowMs;

            int foreground = ForegroundPid();
            int pid = -1;

            List<double> list;
            if (batch.TryGetValue(foreground, out list) && list.Count >= 2 && foreground != ownPid)
            {
                pid = foreground;
            }
            else
            {
                int best = 0;
                foreach (KeyValuePair<int, List<double>> pair in batch)
                {
                    if (pair.Key == ownPid || pair.Key == 0) continue;
                    if (pair.Value.Count > best) { best = pair.Value.Count; pid = pair.Key; }
                }
                if (best < 5) pid = -1;
            }

            if (pid < 0)
            {
                lastTimestamp.Clear();
                return null;
            }

            List<double> times = batch[pid];
            times.Sort();

            var deltas = new List<double>(times.Count);
            double previous;
            bool hasPrevious = lastTimestamp.TryGetValue(pid, out previous);
            foreach (double t in times)
            {
                if (hasPrevious && t > previous) deltas.Add(t - previous);
                previous = t;
                hasPrevious = true;
            }
            lastTimestamp.Clear();
            lastTimestamp[pid] = times[times.Count - 1];

            if (deltas.Count == 0) return null;

            deltas.Sort();
            return new FpsSecond
            {
                T = DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
                Fps = times.Count / seconds,
                Frames = times.Count,
                AvgMs = deltas.Average(),
                P99Ms = Percentile(deltas, 0.99),
                MaxMs = deltas[deltas.Count - 1],
                Process = NameOf(pid)
            };
        }

        public void Dispose()
        {
            try { if (session != null) session.Dispose(); } catch (Exception) { }
        }
    }
}
