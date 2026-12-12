using System.Runtime.Versioning;
using LibreHardwareMonitor.Hardware;
using Microsoft.Win32;

[assembly: SupportedOSPlatform("windows")]

namespace LhmBridge;

internal sealed class LhmHardwareFactory : IHardwareFactory
{
    public bool IsDriverInstalled()
    {
        // PawnIo.IsInstalled caches its registry result in a static constructor. Re-read the
        // same registration on each retry instead; registration is NOT a device-ready claim.
        const string path = @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO";
        using var registry = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64);
        using var registration = registry.OpenSubKey(path);
        return Version.TryParse(registration?.GetValue("DisplayVersion") as string, out _);
    }
    public IHardwareSession Create() => new LhmHardwareSession();
}

internal sealed class LhmHardwareSession : IHardwareSession
{
    private readonly Computer computer = new();
    public void Open(CancellationToken cancellation)
    {
        cancellation.ThrowIfCancellationRequested();
        // Complete LHM's _open transition before constructing enabled hardware groups.
        // Otherwise an exception in AddGroups leaves _open=false and Close is a no-op.
        computer.Open();
        cancellation.ThrowIfCancellationRequested();
        computer.IsMotherboardEnabled = true;
        cancellation.ThrowIfCancellationRequested();
        computer.IsCpuEnabled = true;
        cancellation.ThrowIfCancellationRequested();
        computer.IsGpuEnabled = true;
        cancellation.ThrowIfCancellationRequested();
    }
    public void Update(CancellationToken cancellation)
    {
        foreach (var hardware in computer.Hardware) UpdateNode(hardware, cancellation);
    }
    private static void UpdateNode(IHardware hardware, CancellationToken cancellation)
    {
        cancellation.ThrowIfCancellationRequested();
        hardware.Update();
        cancellation.ThrowIfCancellationRequested();
        foreach (var child in hardware.SubHardware) UpdateNode(child, cancellation);
    }
    public IReadOnlyList<HardwareReading> Read() => computer.Hardware.Select(ReadNode).ToArray();
    private static HardwareReading ReadNode(IHardware hardware) => new(
        hardware.HardwareType switch
        {
            HardwareType.Cpu => DeviceKind.Cpu,
            HardwareType.GpuNvidia => DeviceKind.GpuNvidia,
            HardwareType.GpuAmd => DeviceKind.GpuAmd,
            HardwareType.GpuIntel => DeviceKind.GpuIntel,
            HardwareType.Motherboard or HardwareType.SuperIO => DeviceKind.Motherboard,
            _ => DeviceKind.Other
        }, hardware.Identifier.ToString(), hardware.Name,
        hardware.Sensors.Select(sensor => new SensorReading(sensor.Name, sensor.SensorType switch
        {
            SensorType.Temperature => ReadingKind.Temperature,
            SensorType.Power => ReadingKind.Power,
            _ => ReadingKind.Other
        }, sensor.Value)).ToArray(), hardware.SubHardware.Select(ReadNode).ToArray());
    public void Close() => computer.Close();
}
