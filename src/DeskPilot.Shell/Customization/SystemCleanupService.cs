using System.IO;
using System.Runtime.Versioning;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Logging.Abstractions;

namespace DeskPilot.Shell.Customization;

/// <summary>
/// Deletes cache and temporary files the current user is allowed to clean up, without
/// touching anything a running application needs. The deletion is limited to well-known
/// disposable locations; system-owned caches or files in use are skipped silently.
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class SystemCleanupService
{
    public sealed record CleanupResult(string Label, int DeletedFiles, long FreedBytes)
    {
        public static CleanupResult Empty(string label) => new(label, 0, 0);
    }

    private readonly ILogger _logger;

    public SystemCleanupService(ILogger<SystemCleanupService>? logger = null)
    {
        _logger = logger ?? NullLogger<SystemCleanupService>.Instance;
    }

    /// <summary>Cleans the process-wide and user temp folders.</summary>
    public CleanupResult CleanTempFolders()
    {
        var total = CleanupResult.Empty("Временные файлы");
        foreach (var folder in CandidateFolders())
        {
            if (string.IsNullOrWhiteSpace(folder) || !Directory.Exists(folder))
            {
                continue;
            }

            foreach (var file in SafeEnumerateFiles(folder))
            {
                total = TryDeleteFile(file, total);
            }

            foreach (var directory in SafeEnumerateDirectories(folder))
            {
                total = TryDeleteDirectory(directory, total);
            }
        }

        return total;
    }

    private static IEnumerable<string> CandidateFolders()
    {
        var list = new List<string>
        {
            Path.GetTempPath()
        };

        var userTemp = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        if (!string.IsNullOrWhiteSpace(userTemp))
        {
            list.Add(Path.Combine(userTemp, "AppData", "Local", "Temp"));
        }

        return list.Distinct(StringComparer.OrdinalIgnoreCase);
    }

    private CleanupResult TryDeleteFile(string path, CleanupResult current)
    {
        try
        {
            var info = new FileInfo(path);
            var size = info.Exists ? info.Length : 0;
            File.Delete(path);
            _logger.LogDebug("Deleted temp file: {Path}", path);
            return current with { DeletedFiles = current.DeletedFiles + 1, FreedBytes = current.FreedBytes + size };
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Security.SecurityException)
        {
            return current;
        }
    }

    private CleanupResult TryDeleteDirectory(string path, CleanupResult current)
    {
        try
        {
            Directory.Delete(path, recursive: true);
            _logger.LogDebug("Deleted temp folder: {Path}", path);
            return current with { DeletedFiles = current.DeletedFiles + 1 };
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Security.SecurityException)
        {
            return current;
        }
    }

    private static IEnumerable<string> SafeEnumerateFiles(string folder)
    {
        IEnumerable<string> results = [];
        try
        {
            results = Directory.Exists(folder) ? Directory.EnumerateFiles(folder) : results;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Security.SecurityException)
        {
            // Skip the folder.
        }

        return results;
    }

    private static IEnumerable<string> SafeEnumerateDirectories(string folder)
    {
        IEnumerable<string> results = [];
        try
        {
            results = Directory.Exists(folder) ? Directory.EnumerateDirectories(folder) : results;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Security.SecurityException)
        {
            // Skip the folder.
        }

        return results;
    }
}