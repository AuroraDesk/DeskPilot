using System.IO;
using System.Runtime.InteropServices;
using System.Runtime.Versioning;
using Microsoft.Win32;

namespace DeskPilot.Shell.Customization;

/// <summary>
/// Snapshot of a few useful system facts, read without elevated privileges. Numbers are
/// rounded for display; nothing here is authoritative enough to drive billing or quotas.
/// </summary>
public sealed record SystemInfo
{
    /// <summary>Windows display version, e.g. "Windows 11 Pro".</summary>
    public required string WindowsVersion { get; init; }

    /// <summary>Registered user or organisation name, or a fallback dash.</summary>
    public required string RegisteredOwner { get; init; }

    /// <summary>Total installed memory in MiB.</summary>
    public required long TotalMemoryMiB { get; init; }

    /// <summary>Total size of the system volume (the one holding the OS) in GiB.</summary>
    public required double SystemDriveTotalGiB { get; init; }

    /// <summary>Free space on the system volume in GiB.</summary>
    public required double SystemDriveFreeGiB { get; init; }
}

/// <summary>
/// Reads a small, curated set of system properties. Kept separate from the registry-accessing
/// services so the query surface stays explicit and test-friendly.
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class SystemInfoService
{
    private static readonly string WindowsKeyPath = @"Software\Microsoft\Windows NT\CurrentVersion";

    public SystemInfo Gather()
    {
        var windows = ReadWindowsInfo();
        var memory = ReadTotalPhysicalMemory();
        var systemDrive = Path.GetPathRoot(Environment.GetFolderPath(Environment.SpecialFolder.Windows));

        var totalMemoryMiB = memory == 0 ? 0 : (long)(memory / (1024 * 1024));
        string systemDriveRoot = string.IsNullOrWhiteSpace(systemDrive) ? "C:\\" : systemDrive;

        double totalGiB = 0, freeGiB = 0;
        try
        {
            var drive = new DriveInfo(systemDriveRoot);
            totalGiB = drive.IsReady ? drive.TotalSize / (1024.0 * 1024 * 1024) : 0;
            freeGiB = drive.IsReady ? drive.AvailableFreeSpace / (1024.0 * 1024 * 1024) : 0;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException)
        {
            // Not fatal: show zeroes rather than fail the whole screen.
        }

        return new SystemInfo
        {
            WindowsVersion = windows.ProductName ?? windows.CurrentVersion ?? "Windows",
            RegisteredOwner = string.IsNullOrWhiteSpace(windows.RegisteredOwner) ? "—" : windows.RegisteredOwner,
            TotalMemoryMiB = totalMemoryMiB,
            SystemDriveTotalGiB = Math.Round(totalGiB, 1),
            SystemDriveFreeGiB = Math.Round(freeGiB, 1)
        };
    }

    private static (string? ProductName, string? CurrentVersion, string? RegisteredOwner) ReadWindowsInfo()
    {
        try
        {
            using var key = Registry.LocalMachine.OpenSubKey(WindowsKeyPath);
            return (
                key?.GetValue("ProductName") as string,
                key?.GetValue("DisplayVersion") as string,
                key?.GetValue("RegisteredOwner") as string);
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            return (null, null, null);
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MemoryStatusEx
    {
        public uint DwLength;
        public uint DwMemoryLoad;
        public ulong UllTotalPhys;
        public ulong UllAvailPhys;
        public ulong UllTotalPageFile;
        public ulong UllAvailPageFile;
        public ulong UllTotalVirtual;
        public ulong UllAvailVirtual;
        public ulong UllAvailExtendedVirtual;
    }

    private static ulong ReadTotalPhysicalMemory()
    {
        var status = new MemoryStatusEx { DwLength = (uint)Marshal.SizeOf<MemoryStatusEx>() };
        return GlobalMemoryStatusEx(ref status) ? status.UllTotalPhys : 0;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GlobalMemoryStatusEx(ref MemoryStatusEx lpBuffer);
}