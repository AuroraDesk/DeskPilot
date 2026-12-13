using System.Diagnostics;
using System.IO;
using System.Runtime.Versioning;
using DeskPilot.Core.Services;
using Microsoft.Extensions.Logging;

namespace DeskPilot.Shell;

/// <summary>
/// Launches applications and opens folders through ShellExecute.
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class ProcessLauncher : IProcessLauncher
{
    private readonly IShortcutResolver _shortcuts;
    private readonly ILogger<ProcessLauncher>? _logger;

    public ProcessLauncher(
        IShortcutResolver shortcuts,
        ILogger<ProcessLauncher>? logger = null)
    {
        ArgumentNullException.ThrowIfNull(shortcuts);
        _shortcuts = shortcuts;
        _logger = logger;
    }

    public bool TryLaunch(string path, out string? error) => TryRun(path, out error);

    public bool TryOpenContainingFolder(string path, out string? error)
    {
        if (string.IsNullOrWhiteSpace(path) || !File.Exists(path))
        {
            error = $"Путь не найден: {path}";
            return false;
        }

        // For a shortcut, open the folder of its target rather than the shortcut itself.
        var folder = Directory.Exists(path)
            ? path
            : Path.GetDirectoryName(ResolveTargetPath(path) ?? path);

        if (string.IsNullOrEmpty(folder) || !Directory.Exists(folder))
        {
            error = $"Папка не найдена: {folder}";
            return false;
        }

        return TryRun(folder, out error);
    }

    private string? ResolveTargetPath(string path)
        => Path.HasExtension(path)
           && string.Equals(Path.GetExtension(path), ".lnk", StringComparison.OrdinalIgnoreCase)
            ? _shortcuts.Resolve(path)?.TargetPath
            : path;

    private bool TryRun(string path, out string? error)
    {
        try
        {
            Process.Start(new ProcessStartInfo(path)
            {
                UseShellExecute = true,
                WorkingDirectory = string.Empty
            });

            _logger?.LogInformation("Launched: {Path}", path);
            error = null;
            return true;
        }
        catch (Exception ex) when (ex is InvalidOperationException or System.ComponentModel.Win32Exception or IOException)
        {
            _logger?.LogWarning(ex, "Failed to launch: {Path}", path);
            error = ex.Message;
            return false;
        }
    }
}
