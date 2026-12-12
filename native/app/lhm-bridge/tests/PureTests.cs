using System.Globalization;
using System.Text.Json;
using LhmBridge;

// Pure executable test harness: no LHM package reference, no real registry/driver/Computer access.
internal static class PureTests
{
    private static int passed, failed;
    private static readonly HardwareReading[] Empty = [];
    private static SensorReading P(string name, double? value) => new(name, ReadingKind.Power, value);
    private static SensorReading T(string name, double? value) => new(name, ReadingKind.Temperature, value);
    private static HardwareReading H(DeviceKind kind, string id, params SensorReading[] sensors) => new(kind, id, "fixture", sensors, []);
    private static HardwareReading Cpu(params SensorReading[] sensors) => H(DeviceKind.Cpu, "/intelcpu/0", sensors);
    private static TempSnapshot Collect(params HardwareReading[] nodes) => SnapshotCollector.Collect(nodes, 1723000000000);
    private static void Equal<T>(T expected, T actual)
    {
        if (!EqualityComparer<T>.Default.Equals(expected, actual)) throw new Exception($"expected {expected}, got {actual}");
    }
    private static void Check(bool condition, string message = "assertion failed") { if (!condition) throw new Exception(message); }
    private static void Test(string name, Action action)
    {
        try { action(); passed++; Console.WriteLine($"PASS {name}"); }
        catch (Exception ex) { failed++; Console.WriteLine($"FAIL {name}: {ex}"); }
    }
    private static int Main()
    {
        Test("protocol: all six keys plus v1 envelope; null retained", () =>
        {
            using var doc = JsonDocument.Parse(JsonSerializer.Serialize(Collect(), JsonContext.Default.TempSnapshot));
            Equal(8, doc.RootElement.EnumerateObject().Count());
            foreach (var key in new[] { "cpu_temp", "gpu_temp", "mb_temp", "cpu_power", "igpu_power" })
                Equal(JsonValueKind.Null, doc.RootElement.GetProperty(key).ValueKind);
            Equal(1723000000000L, doc.RootElement.GetProperty("timestamp").GetInt64());
            Equal(1, doc.RootElement.GetProperty("protocol_version").GetInt32());
            Equal("sample", doc.RootElement.GetProperty("status").GetString());
        });
        Test("protocol: invariant numeric JSON", () =>
        {
            var previous = CultureInfo.CurrentCulture;
            try
            {
                CultureInfo.CurrentCulture = CultureInfo.GetCultureInfo("fr-FR");
                string json = JsonSerializer.Serialize(Collect(Cpu(T("CPU Package", 55.25))), JsonContext.Default.TempSnapshot);
                using var doc = JsonDocument.Parse(json);
                Equal(55.25, doc.RootElement.GetProperty("cpu_temp").GetDouble());
            }
            finally { CultureInfo.CurrentCulture = previous; }
        });
        Test("protocol: diagnostics/debug exclusively stderr and lines parse", () =>
        {
            var stdout = new StringWriter(); var stderr = new StringWriter();
            var output = new JsonLineOutput(stdout, stderr);
            output.Diagnostic("warning"); output.Dump([Cpu(P("CPU Package", 12))]);
            output.Snapshot(Collect()); output.State(new BridgeState("retrying", "PAWNIO_NOT_INSTALLED", 15000));
            var lines = stdout.ToString().Split(Environment.NewLine, StringSplitOptions.RemoveEmptyEntries);
            Equal(2, lines.Length);
            foreach (var line in lines) { using var doc = JsonDocument.Parse(line); Equal(JsonValueKind.Object, doc.RootElement.ValueKind); }
            Check(stderr.ToString().Contains("warning") && stderr.ToString().Contains("SENSOR:"));
            Check(!stdout.ToString().Contains("SENSOR:"));
        });
        Test("protocol: initializing has no fake error/readings", () =>
        {
            using var doc = JsonDocument.Parse(JsonSerializer.Serialize(new BridgeState("initializing"), JsonContext.Default.BridgeState));
            Equal(2, doc.RootElement.EnumerateObject().Count());
            Equal("initializing", doc.RootElement.GetProperty("status").GetString());
        });
        Test("selection: CPU Graphics exact CPU power domain", () =>
        {
            var snap = Collect(Cpu(P("CPU Package", 40), P("CPU Graphics", 5.5)));
            Equal<double?>(40, snap.cpu_power); Equal<double?>(5.5, snap.igpu_power);
        });
        Test("selection: Windows IntelIntegratedGpu GPU Power", () =>
            Equal<double?>(4, Collect(H(DeviceKind.GpuIntel, "/gpu-intel-integrated/device", P("GPU Power", 4))).igpu_power));
        Test("selection: Intel discrete/ambiguous identifiers rejected", () =>
        {
            foreach (var id in new[] { "/gpu-intel/device", "/gpu-intel-integrated-evil/device", "/gpu-intel-integrated", "/other/device" })
                Equal<double?>(null, Collect(H(DeviceKind.GpuIntel, id, P("GPU Power", 99), P("CPU Graphics", 88))).igpu_power);
        });
        Test("selection: NVIDIA AMD and mislabeled vendor never become iGPU", () =>
        {
            foreach (var kind in new[] { DeviceKind.GpuNvidia, DeviceKind.GpuAmd, DeviceKind.Other })
                Equal<double?>(null, Collect(H(kind, "/gpu-intel-integrated/device", P("GPU Power", 77))).igpu_power);
        });
        Test("selection: no Graphics fuzzy match or package borrowing", () =>
        {
            var snap = Collect(Cpu(P("CPU Package", 45), P("Graphics", 8), P("CPU Graphics Estimate", 9)),
                H(DeviceKind.GpuIntel, "/gpu-intel-integrated/device", P("GPU Package", 20), P("GPU Total", 30)));
            Equal<double?>(null, snap.igpu_power);
        });
        Test("selection: CPU power package only not core/graphics max", () =>
        {
            Equal<double?>(null, Collect(Cpu(P("CPU Cores", 9), P("CPU Graphics", 15), P("CPU Platform", 90))).cpu_power);
            Equal<double?>(10, Collect(Cpu(P("CPU Cores", 99), P("CPU Package", 10))).cpu_power);
        });
        Test("selection: exact CPU domain wins without double counting", () =>
        {
            var snap = Collect(Cpu(P("CPU Graphics", 3)), H(DeviceKind.GpuIntel, "/gpu-intel-integrated/x", P("GPU Power", 6)));
            Equal<double?>(3, snap.igpu_power);
        });
        Test("selection: zero valid; null negative nonfinite rejected", () =>
        {
            foreach (double? value in new double?[] { null, -1, double.NaN, double.PositiveInfinity, double.NegativeInfinity, double.MaxValue })
                Equal<double?>(null, Collect(Cpu(P("CPU Graphics", value))).igpu_power);
            Equal<double?>(0, Collect(Cpu(P("CPU Graphics", 0))).igpu_power);
        });
        Test("selection: package/core priority independent of iteration order", () =>
        {
            var sensors = new[] { T("CPU Core 1", 99), T("CPU Package", 50), T("CPU Package", 60), T("CPU Core 2", 77) };
            Equal<double?>(60, Collect(Cpu(sensors)).cpu_temp);
            Equal<double?>(60, Collect(Cpu(sensors.Reverse().ToArray())).cpu_temp);
            Equal<double?>(99, Collect(Cpu(T("CPU Core 2", 77), T("CPU Core 1", 99))).cpu_temp);
        });
        Test("selection: distance-to-TjMax not an absolute temperature", () =>
            Equal<double?>(null, Collect(Cpu(T("Core #1 Distance to TjMax", 72))).cpu_temp));
        Test("selection: GPU core preference excludes hotspots", () =>
        {
            Equal<double?>(60, Collect(H(DeviceKind.GpuNvidia, "/gpu-nvidia/x", T("GPU Memory", 75), T("GPU Core", 60),
                T("GPU Hot Spot", 95), T("GPU Junction", 105), T("GPU Hotspot", 90))).gpu_temp);
            Equal<double?>(null, Collect(H(DeviceKind.GpuAmd, "/gpu-amd/x", T("Junction", 95))).gpu_temp);
        });
        Test("selection: recursive motherboard descendants", () =>
        {
            var leaf = H(DeviceKind.Motherboard, "/board/sio/child", T("System", 43));
            var middle = new HardwareReading(DeviceKind.Other, "/board/sio", "fixture", [], [leaf]);
            var root = new HardwareReading(DeviceKind.Motherboard, "/board", "fixture", [T("Board", 35)], [middle]);
            Equal<double?>(43, Collect(root).mb_temp);
        });
        Test("selection: max same-priority multi-device deterministic not sum", () =>
        {
            var a = Cpu(P("CPU Package", 30), P("CPU Graphics", 3));
            var b = Cpu(P("CPU Package", 50), P("CPU Graphics", 5));
            Equal<double?>(50, Collect(a, b).cpu_power); Equal<double?>(5, Collect(b, a).igpu_power);
        });
        Test("lifetime: pre-cancel creates no instance", () =>
        {
            using var fixture = new Fixture(); fixture.Stop.Request();
            Equal(0, fixture.Run()); Equal(0, fixture.Factory.Created.Count); Equal(0, fixture.Factory.Probes);
        });
        Test("lifetime: once success closes exactly once", () =>
        {
            using var f = new Fixture(); Equal(0, f.Run(once: true));
            Equal(1, f.Session.Opens); Equal(1, f.Session.Updates); Equal(1, f.Session.Closes);
            Equal(1, f.Output.Samples.Count); Equal(0, f.Clock.Delays.Count); Equal(0, f.Output.States.Count);
        });
        Test("lifetime: EOF observed while Open in progress; Close only after return", () =>
        {
            using var f = new Fixture(); using var input = new GatedReader();
            var watcher = StdinLifetime.Start(input, f.Stop);
            f.Session.OnOpen = () =>
            {
                Check(input.Entered.Wait(3000), "stdin watcher never entered");
                input.Release.Set(); Check(watcher.Join(3000), "EOF watcher did not finish");
                Check(f.Stop.Token.IsCancellationRequested); Equal(0, f.Session.Closes);
            };
            Equal(0, f.Run()); Equal(1, f.Session.Closes); Equal(0, f.Session.Updates); Equal(0, f.Output.Samples.Count);
        });
        Test("lifetime: stdin I/O failure cancels before hardware", () =>
        {
            using var f = new Fixture(); var watcher = StdinLifetime.Start(new ThrowingReader(), f.Stop);
            Check(watcher.Join(3000)); Equal(0, f.Run()); Equal(0, f.Factory.Created.Count);
        });
        Test("lifetime: cancellation during Update stops publish and closes", () =>
        {
            using var f = new Fixture(); f.Session.OnUpdate = f.Stop.Request;
            Equal(0, f.Run()); Equal(1, f.Session.Closes); Equal(0, f.Output.Samples.Count);
        });
        Test("lifetime: Open throw closes partial instance once", () =>
        {
            using var f = new Fixture(); f.Session.OnOpen = () => throw new InvalidOperationException("open fixture");
            Equal(1, f.Run(once: true)); Equal(1, f.Session.Closes); Equal(0, f.Session.Updates);
            Equal("INITIALIZATION_FAILED", f.Output.States.Single().error); Equal(0, f.Output.States.Single().retry_after_ms);
        });
        Test("lifetime: Update throw closes and emits error not stale sample", () =>
        {
            using var f = new Fixture(); f.Session.OnUpdate = () => throw new InvalidOperationException("update fixture");
            Equal(1, f.Run(once: true)); Equal(1, f.Session.Closes); Equal(0, f.Output.Samples.Count);
            Equal("UPDATE_FAILED", f.Output.States.Single().error);
        });
        Test("lifetime: output pipe failure still closes exactly once", () =>
        {
            using var f = new Fixture(); f.Output.OnSample = _ => throw new IOException("broken pipe fixture");
            Equal(1, f.Run(once: true)); Equal(1, f.Session.Closes);
        });
        Test("lifetime: Close failure refuses retries/overlapping instance", () =>
        {
            using var f = new Fixture(); f.Session.OnUpdate = () => throw new InvalidOperationException("update fixture");
            f.Session.OnClose = () => throw new InvalidOperationException("close fixture");
            Equal(1, f.Run()); Equal(1, f.Session.Closes); Equal(1, f.Factory.Created.Count); Equal(0, f.Clock.Delays.Count);
        });
        Test("retry: missing driver once exits 2 without hardware", () =>
        {
            using var f = new Fixture(); f.Factory.Probe = () => false;
            Equal(2, f.Run(once: true)); Equal(0, f.Factory.Created.Count); Equal(0, f.Clock.Delays.Count);
            Equal("PAWNIO_NOT_INSTALLED", f.Output.States.Single().error); Equal(0, f.Output.States.Single().retry_after_ms);
        });
        Test("retry: probe exception once exits 1 without hardware", () =>
        {
            using var f = new Fixture(); f.Factory.Probe = () => throw new IOException("registry fixture");
            Equal(1, f.Run(once: true)); Equal("DRIVER_PROBE_FAILED", f.Output.States.Single().error);
            Equal(0, f.Factory.Created.Count);
        });
        Test("retry: missing driver 15s cadence stops on cancellation", () =>
        {
            using var f = new Fixture(); f.Factory.Probe = () => false;
            f.Clock.OnDelay = _ => f.Stop.Request(); Equal(0, f.Run());
            Equal(TimeSpan.FromSeconds(15), f.Clock.Delays.Single()); Equal(1, f.Factory.Probes);
            Equal(15000, f.Output.States.Last().retry_after_ms); Equal(0, f.Factory.Created.Count);
        });
        Test("retry: missing registration re-probed then sample recovery", () =>
        {
            using var f = new Fixture(); f.Factory.Probe = () => f.Factory.Probes > 1;
            f.Output.OnSample = _ => f.Stop.Request(); Equal(0, f.Run());
            Equal(2, f.Factory.Probes); Equal(1, f.Session.Closes); Equal(1, f.Output.Samples.Count);
            Equal("initializing,retrying,initializing", string.Join(',', f.Output.States.Select(x => x.status)));
        });
        Test("retry: initialization failure cleans before 15s delay and next instance", () =>
        {
            using var f = new Fixture(); var first = new FakeSession { OnOpen = () => throw new Exception("first fixture") };
            f.Factory.Make = () => f.Factory.Created.Count == 0 ? first : f.Session;
            f.Clock.OnDelay = _ => Equal(1, first.Closes);
            f.Output.OnSample = _ => f.Stop.Request(); Equal(0, f.Run());
            Equal(1, first.Closes); Equal(1, f.Session.Closes); Equal(2, f.Factory.Created.Count);
            Equal(TimeSpan.FromSeconds(15), f.Clock.Delays.Single());
        });
        Test("retry: all-null samples expire after 15s then wait 15s", () =>
        {
            using var f = new Fixture(); f.Session.Data = Empty;
            f.Clock.OnDelay = duration => { if (duration == BridgeRunner.RetryInterval) f.Stop.Request(); };
            Equal(0, f.Run()); Equal(16, f.Output.Samples.Count); Equal(1, f.Session.Closes);
            Equal("NO_SENSOR_DATA", f.Output.States.Last().error);
            Equal(15, f.Clock.Delays.Count(x => x == BridgeRunner.SampleInterval));
            Check(f.Output.Samples.All(x => !x.HasConsumerData));
        });
        Test("retry: motherboard-only not valid consumer data", () =>
        {
            var snap = Collect(H(DeviceKind.Motherboard, "/board", T("board", 42)));
            Check(!snap.HasConsumerData); Equal<double?>(42, snap.mb_temp);
        });
        Test("retry: valid samples maintain 1s cadence until cancellation", () =>
        {
            using var f = new Fixture(); f.Output.OnSample = _ => { if (f.Output.Samples.Count == 3) f.Stop.Request(); };
            Equal(0, f.Run()); Equal(3, f.Output.Samples.Count); Equal(2, f.Clock.Delays.Count);
            Check(f.Clock.Delays.All(x => x == BridgeRunner.SampleInterval)); Equal(1, f.Session.Closes);
        });
        Test("lifetime: Request after Dispose is harmless for background EOF", () =>
        { var stop = new StopSignal(); stop.Dispose(); stop.Request(); });
        Test("lifetime: Close failure wins over cancellation during Open", () =>
        {
            using var f = new Fixture(); f.Session.OnOpen = f.Stop.Request;
            f.Session.OnClose = () => throw new IOException("close after cancel fixture");
            Equal(1, f.Run()); Equal(1, f.Session.Closes); Equal(0, f.Session.Updates);
        });
        Test("lifetime: Create throw cannot close nonexistent instance", () =>
        {
            using var f = new Fixture(); f.Factory.Make = () => throw new Exception("factory fixture");
            Equal(1, f.Run(once: true)); Equal(0, f.Session.Closes);
            Equal("INITIALIZATION_FAILED", f.Output.States.Single().error);
        });
        Test("retry: EOF during 15s delay prevents another probe", () =>
        {
            using var f = new Fixture(); using var input = new GatedReader(); f.Factory.Probe = () => false;
            var watcher = StdinLifetime.Start(input, f.Stop);
            f.Clock.OnDelay = _ => { input.Release.Set(); Check(watcher.Join(3000)); };
            Equal(0, f.Run()); Equal(1, f.Factory.Probes); Equal(0, f.Factory.Created.Count);
        });
        Console.WriteLine($"RESULT: {passed} passed, {failed} failed; real hardware calls: 0");
        return failed == 0 ? 0 : 1;
    }

    private sealed class FakeSession : IHardwareSession
    {
        public int Opens, Updates, Closes;
        public Action? OnOpen, OnUpdate, OnClose;
        public IReadOnlyList<HardwareReading> Data = [Cpu(T("CPU Package", 50), P("CPU Package", 20))];
        public void Open(CancellationToken cancellation) { Opens++; OnOpen?.Invoke(); }
        public void Update(CancellationToken cancellation) { Updates++; OnUpdate?.Invoke(); }
        public IReadOnlyList<HardwareReading> Read() => Data;
        public void Close() { Closes++; OnClose?.Invoke(); }
    }
    private sealed class FakeFactory : IHardwareFactory
    {
        public int Probes;
        public Func<bool> Probe = () => true;
        public Func<FakeSession> Make = () => new FakeSession();
        public List<FakeSession> Created = [];
        public bool IsDriverInstalled() { Probes++; return Probe(); }
        public IHardwareSession Create() { var session = Make(); Created.Add(session); return session; }
    }
    private sealed class FakeClock : IBridgeClock
    {
        public long Timestamp => 1723000000000 + ElapsedMilliseconds;
        public long ElapsedMilliseconds { get; private set; }
        public List<TimeSpan> Delays = [];
        public Action<TimeSpan>? OnDelay;
        public void Delay(TimeSpan duration, CancellationToken cancellation)
        {
            cancellation.ThrowIfCancellationRequested(); Delays.Add(duration); OnDelay?.Invoke(duration);
            cancellation.ThrowIfCancellationRequested(); ElapsedMilliseconds += (long)duration.TotalMilliseconds;
            if (Delays.Count > 100) throw new Exception("test runaway guard");
        }
    }
    private sealed class FakeOutput : IBridgeOutput
    {
        public List<TempSnapshot> Samples = [];
        public List<BridgeState> States = [];
        public Action<TempSnapshot>? OnSample;
        public void Snapshot(TempSnapshot snapshot) { Samples.Add(snapshot); OnSample?.Invoke(snapshot); }
        public void State(BridgeState state) => States.Add(state);
        public void Diagnostic(string message) { }
        public void Dump(IReadOnlyList<HardwareReading> hardware) { }
    }
    private sealed class Fixture : IDisposable
    {
        public StopSignal Stop = new();
        public FakeSession Session = new();
        public FakeFactory Factory = new();
        public FakeClock Clock = new();
        public FakeOutput Output = new();
        public Fixture() { Factory.Make = () => Session; }
        public int Run(bool once = false) => new BridgeRunner(Factory, Clock, Output).Run(once, false, Stop.Token);
        public void Dispose() => Stop.Dispose();
    }
    private sealed class GatedReader : TextReader
    {
        public readonly ManualResetEventSlim Entered = new(), Release = new();
        public override int Read() { Entered.Set(); Check(Release.Wait(3000), "test EOF release timeout"); return -1; }
        protected override void Dispose(bool disposing) { Entered.Dispose(); Release.Dispose(); base.Dispose(disposing); }
    }
    private sealed class ThrowingReader : TextReader
    {
        public override int Read() => throw new IOException("stdin fixture");
    }
}
