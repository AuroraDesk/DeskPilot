using System.IO;
using System.Runtime.Versioning;
using Microsoft.Win32;

namespace DeskPilot.Shell;

/// <summary>
/// Registers the application to start with Windows by writing the <c>HKCU\...\Run</c> value.
/// The current user's Run key is writable without administrative rights; an elevated start is
/// never required. Reading and writing go through the same key so the state can be queried.
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class AutoStartService
{
    /// <summary>Value name under the user Run key.</summary>
    internal const string RunValueName = "DeskPilot";

    private static readonly string RunKeyPath =
        @"Software\Microsoft\Windows\CurrentVersion\Run";

    /// <summary>
    /// The configured command line, with a quoted executable path and the current portable
    /// flag when it is in use. The rest of the command line is not replayed on startup, so
    /// <c>--reset</c> is never triggered by autostart.
    /// </summary>
    public string BuildCommandLine(bool isPortable)
    {
        var exe = Environment.ProcessPath
                  ?? throw new InvalidOperationException("Unable to locate the executable path.");
        var flags = isPortable ? " --portable" : string.Empty;
        return $"\"{exe}\"{flags}";
    }

    /// <summary>
    /// Writes (or removes) the Run value. Returns true on success; a registry error returns
    /// false and does not rethrow, because autostart must never block the palette.
    /// </summary>
    public bool SetEnabled(bool enabled, bool isPortable)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath, writable: true)
                            ?? Registry.CurrentUser.CreateSubKey(RunKeyPath);

            if (key is null)
            {
                return false;
            }

            if (enabled)
            {
                key.SetValue(RunValueName, BuildCommandLine(isPortable), RegistryValueKind.String);
            }
            else
            {
                key.DeleteValue(RunValueName, throwOnMissingValue: false);
            }

            return true;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            return false;
        }
    }

    /// <summary>
    /// True when the Run value is currently present. A present value with a different command
    /// line still counts as "enabled" — it means autostart is provisioned.
    /// </summary>
    public bool IsEnabled()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath);
            return key?.GetValue(RunValueName) is not null;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            return false;
        }
    }
}