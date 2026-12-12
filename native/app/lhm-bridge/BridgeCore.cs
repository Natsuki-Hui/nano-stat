using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace LhmBridge;

[JsonSerializable(typeof(TempSnapshot))]
[JsonSerializable(typeof(BridgeState))]
internal partial class JsonContext : JsonSerializerContext { }

internal sealed class TempSnapshot
{
    public int protocol_version => 1;
    public string status => "sample";
    public double? cpu_temp { get; init; }
    public double? gpu_temp { get; init; }
    public double? mb_temp { get; init; }
    public double? cpu_power { get; init; }
    public double? igpu_power { get; init; }
    public long timestamp { get; init; }
    // Mirrors the consumer's freshness predicate; motherboard-only readings do not count.
    [JsonIgnore] public bool HasConsumerData => cpu_temp.HasValue || gpu_temp.HasValue || cpu_power.HasValue || igpu_power.HasValue;
}
internal sealed record BridgeState(string status,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] string? error = null,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] int? retry_after_ms = null)
{
    public int protocol_version => 1;
}
internal enum DeviceKind { Other, Cpu, GpuNvidia, GpuAmd, GpuIntel, Motherboard }
internal enum ReadingKind { Other, Temperature, Power }
internal sealed record SensorReading(string Name, ReadingKind Kind, double? Value);
internal sealed record HardwareReading(DeviceKind Kind, string Identifier, string Name,
    IReadOnlyList<SensorReading> Sensors, IReadOnlyList<HardwareReading> Children);

internal static class SnapshotCollector
{
    public static TempSnapshot Collect(IEnumerable<HardwareReading> hardware, long timestamp)
    {
        double? cpuPackageTemp = null, cpuFallbackTemp = null, gpuCore = null, gpuFallback = null;
        double? board = null, packagePower = null, graphicsPower = null, integratedPower = null;
        foreach (var node in Flatten(hardware))
        {
            foreach (var sensor in node.Sensors)
            {
                if (sensor.Value is not double value || !double.IsFinite(value) || Math.Abs(value) > float.MaxValue)
                    continue;
                if (sensor.Kind == ReadingKind.Power && value < 0) continue;
                if (node.Kind == DeviceKind.Cpu)
                {
                    if (sensor.Kind == ReadingKind.Power)
                    {
                        if (EqualsName(sensor.Name, "CPU Package") || EqualsName(sensor.Name, "Package"))
                            Max(ref packagePower, value);
                        if (EqualsName(sensor.Name, "CPU Graphics")) Max(ref graphicsPower, value);
                    }
                    else if (sensor.Kind == ReadingKind.Temperature && !Contains(sensor.Name, "Distance to TjMax"))
                    {
                        if (Contains(sensor.Name, "Package")) Max(ref cpuPackageTemp, value);
                        else Max(ref cpuFallbackTemp, value);
                    }
                }
                else if (node.Kind is DeviceKind.GpuNvidia or DeviceKind.GpuAmd or DeviceKind.GpuIntel)
                {
                    if (sensor.Kind == ReadingKind.Temperature && !Contains(sensor.Name, "Hot Spot") &&
                        !Contains(sensor.Name, "Hotspot") && !Contains(sensor.Name, "Junction"))
                    {
                        if (Contains(sensor.Name, "Core")) Max(ref gpuCore, value);
                        else Max(ref gpuFallback, value);
                    }
                    // LHM 0.9.6 IntelIntegratedGpu uses this exact identifier root and PP1 energy domain.
                    // GpuIntel alone is NOT sufficient: IntelDiscreteGpu has the same HardwareType.
                    if (node.Kind == DeviceKind.GpuIntel &&
                        node.Identifier.StartsWith("/gpu-intel-integrated/", StringComparison.Ordinal) &&
                        sensor.Kind == ReadingKind.Power && EqualsName(sensor.Name, "GPU Power"))
                        Max(ref integratedPower, value);
                }
                else if (node.Kind == DeviceKind.Motherboard && sensor.Kind == ReadingKind.Temperature)
                    Max(ref board, value);
            }
        }
        return new TempSnapshot
        {
            cpu_temp = cpuPackageTemp ?? cpuFallbackTemp, gpu_temp = gpuCore ?? gpuFallback,
            mb_temp = board, cpu_power = packagePower, igpu_power = graphicsPower ?? integratedPower,
            timestamp = timestamp
        };
    }

    private static IEnumerable<HardwareReading> Flatten(IEnumerable<HardwareReading> hardware)
    {
        foreach (var node in hardware)
        {
            yield return node;
            foreach (var child in Flatten(node.Children)) yield return child;
        }
    }
    private static bool EqualsName(string value, string expected) => value.Equals(expected, StringComparison.OrdinalIgnoreCase);
    private static bool Contains(string value, string expected) => value.Contains(expected, StringComparison.OrdinalIgnoreCase);
    private static void Max(ref double? target, double value) => target = target is double previous ? Math.Max(previous, value) : value;
}

internal interface IHardwareSession
{
    void Open(CancellationToken cancellation);
    void Update(CancellationToken cancellation);
    IReadOnlyList<HardwareReading> Read();
    void Close();
}
internal interface IHardwareFactory
{
    bool IsDriverInstalled();
    IHardwareSession Create();
}
internal interface IBridgeClock
{
    long Timestamp { get; }
    long ElapsedMilliseconds { get; }
    void Delay(TimeSpan duration, CancellationToken cancellation);
}
internal sealed class SystemBridgeClock : IBridgeClock
{
    private readonly Stopwatch elapsed = Stopwatch.StartNew();
    public long Timestamp => DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    public long ElapsedMilliseconds => elapsed.ElapsedMilliseconds;
    public void Delay(TimeSpan duration, CancellationToken cancellation)
    {
        cancellation.ThrowIfCancellationRequested();
        if (cancellation.WaitHandle.WaitOne(duration)) cancellation.ThrowIfCancellationRequested();
    }
}
internal interface IBridgeOutput
{
    void Snapshot(TempSnapshot snapshot);
    void State(BridgeState state);
    void Diagnostic(string message);
    void Dump(IReadOnlyList<HardwareReading> hardware);
}
internal sealed class JsonLineOutput(TextWriter stdout, TextWriter stderr) : IBridgeOutput
{
    public void Snapshot(TempSnapshot snapshot) => Write(JsonSerializer.Serialize(snapshot, JsonContext.Default.TempSnapshot));
    public void State(BridgeState state) => Write(JsonSerializer.Serialize(state, JsonContext.Default.BridgeState));
    private void Write(string json) { stdout.WriteLine(json); stdout.Flush(); }
    public void Diagnostic(string message)
    {
        // Diagnostic failure must not prevent hardware cleanup.
        try { stderr.WriteLine(message); stderr.Flush(); } catch (IOException) { } catch (ObjectDisposedException) { }
    }
    public void Dump(IReadOnlyList<HardwareReading> hardware)
    {
        foreach (var node in hardware)
        {
            Diagnostic($"HW: {node.Kind} / {node.Identifier} / {node.Name}");
            foreach (var sensor in node.Sensors)
                Diagnostic($"  SENSOR: {sensor.Kind} / {sensor.Name} = {sensor.Value}");
            Dump(node.Children);
        }
    }
}

internal sealed class BridgeRunner(IHardwareFactory factory, IBridgeClock clock, IBridgeOutput output)
{
    internal static readonly TimeSpan RetryInterval = TimeSpan.FromSeconds(15);
    internal static readonly TimeSpan SampleInterval = TimeSpan.FromSeconds(1);

    public int Run(bool once, bool debug, CancellationToken cancellation)
    {
        try
        {
            while (!cancellation.IsCancellationRequested)
            {
                if (!once) output.State(new BridgeState("initializing"));
                bool driverInstalled;
                try { driverInstalled = factory.IsDriverInstalled(); }
                catch (Exception ex)
                {
                    output.Diagnostic($"ERROR: driver probe failed: {ex.Message}");
                    if (cancellation.IsCancellationRequested) return 0;
                    output.State(new BridgeState("retrying", "DRIVER_PROBE_FAILED", once ? 0 : 15000));
                    if (once) return 1;
                    clock.Delay(RetryInterval, cancellation);
                    continue;
                }
                cancellation.ThrowIfCancellationRequested();
                if (!driverInstalled)
                {
                    output.State(new BridgeState("retrying", "PAWNIO_NOT_INSTALLED", once ? 0 : 15000));
                    output.Diagnostic("PawnIO registration not found. No driver is installed or changed by this bridge.");
                    if (once) return 2;
                    clock.Delay(RetryInterval, cancellation);
                    continue;
                }

                IHardwareSession? session = null;
                string? failure = null;
                bool closeFailed = false;
                try
                {
                    try
                    {
                        session = factory.Create();
                        cancellation.ThrowIfCancellationRequested();
                        session.Open(cancellation);
                        cancellation.ThrowIfCancellationRequested();
                    }
                    catch (OperationCanceledException) when (cancellation.IsCancellationRequested) { throw; }
                    catch (Exception ex)
                    {
                        failure = "INITIALIZATION_FAILED";
                        output.Diagnostic($"ERROR: hardware initialization failed: {ex.Message}");
                    }
                    if (failure is null)
                    {
                        long lastData = clock.ElapsedMilliseconds;
                        bool dumped = false;
                        while (!cancellation.IsCancellationRequested)
                        {
                            TempSnapshot? snapshot = null;
                            try
                            {
                                session!.Update(cancellation);
                                cancellation.ThrowIfCancellationRequested();
                                var hardware = session.Read();
                                snapshot = SnapshotCollector.Collect(hardware, clock.Timestamp);
                                if (debug && !dumped) { output.Dump(hardware); dumped = true; }
                            }
                            catch (OperationCanceledException) when (cancellation.IsCancellationRequested) { throw; }
                            catch (Exception ex)
                            {
                                failure = "UPDATE_FAILED";
                                output.Diagnostic($"ERROR: hardware update failed: {ex.Message}");
                            }
                            cancellation.ThrowIfCancellationRequested();
                            // Failed updates emit a control error after cleanup, never a false sample.
                            if (failure is not null) break;
                            output.Snapshot(snapshot!);
                            if (once) break;
                            if (snapshot!.HasConsumerData) lastData = clock.ElapsedMilliseconds;
                            if (clock.ElapsedMilliseconds - lastData >= RetryInterval.TotalMilliseconds)
                            {
                                failure = "NO_SENSOR_DATA";
                                output.Diagnostic("WARN: no consumer sensor data for 15 seconds; closing before retry.");
                                break;
                            }
                            clock.Delay(SampleInterval, cancellation);
                        }
                    }
                }
                catch (OperationCanceledException) when (cancellation.IsCancellationRequested)
                {
                    // Continue past finally so a Close failure still wins over successful cancellation.
                }
                finally
                {
                    // This is the sole Close call site, including a partially failed Open.
                    if (session is not null)
                    {
                        try { session.Close(); }
                        catch (Exception ex)
                        {
                            closeFailed = true;
                            output.Diagnostic($"ERROR: hardware close failed; refusing another instance: {ex.Message}");
                        }
                    }
                }
                if (closeFailed) return 1;
                if (cancellation.IsCancellationRequested) return 0;
                if (failure is not null)
                    output.State(new BridgeState("retrying", failure, once ? 0 : 15000));
                if (once) return failure is not null ? 1 : 0;
                clock.Delay(RetryInterval, cancellation);
            }
            return 0;
        }
        catch (OperationCanceledException) when (cancellation.IsCancellationRequested) { return 0; }
        catch (Exception ex)
        {
            output.Diagnostic($"ERROR: bridge stopped: {ex.Message}");
            return 1;
        }
    }
}

// A background stdin reader never calls Exit or closes hardware concurrently with Open/Update.
internal sealed class StopSignal : IDisposable
{
    private readonly object gate = new();
    private readonly CancellationTokenSource source = new();
    private bool disposed;
    public CancellationToken Token => source.Token;
    public void Request()
    {
        lock (gate) { if (!disposed) source.Cancel(); }
    }
    public void Dispose()
    {
        lock (gate) { disposed = true; source.Dispose(); }
    }
}
internal static class StdinLifetime
{
    public static Thread Start(TextReader input, StopSignal stop)
    {
        var startGate = new object();
        bool started = false;
        var thread = new Thread(() =>
        {
            lock (startGate) { started = true; Monitor.Pulse(startGate); }
            try { while (input.Read() != -1) { if (stop.Token.IsCancellationRequested) return; } }
            catch (IOException) { }
            catch (ObjectDisposedException) { }
            finally { stop.Request(); }
        }) { IsBackground = true, Name = "lhm-stdin-eof" };
        lock (startGate)
        {
            thread.Start();
            while (!started) Monitor.Wait(startGate); // watcher has entered before any hardware creation/Open
        }
        return thread;
    }
}
