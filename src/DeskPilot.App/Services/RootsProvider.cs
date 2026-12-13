using System.IO;
using DeskPilot.Core.Configuration;
using DeskPilot.Core.Security;
using DeskPilot.Core.Services;
using DeskPilot.Data.Repositories;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Keeps the watched folder list in memory and in the <c>roots</c> table. On first run the
/// list is seeded from <see cref="AppSettings.DefaultRoots"/>.
/// </summary>
public sealed class RootsProvider : IRootsProvider
{
    private readonly RootsRepository _repository;
    private readonly PathGuard _guard;
    private readonly ILogger<RootsProvider>? _logger;
    private List<string> _roots = [];

    public RootsProvider(
        RootsRepository repository,
        PathGuard guard,
        ILogger<RootsProvider>? logger = null)
    {
        ArgumentNullException.ThrowIfNull(repository);
        ArgumentNullException.ThrowIfNull(guard);

        _repository = repository;
        _guard = guard;
        _logger = logger;

        Reload();
    }

    public IReadOnlyList<string> Roots => _roots;

    public event EventHandler<RootsChangedEventArgs>? Changed;

    public IReadOnlyList<string> Reload()
    {
        var stored = _repository.LoadAll();

        if (stored.Count == 0)
        {
            var seeded = Clean(AppSettings.DefaultRoots);
            _repository.SaveAll(seeded);
            _roots = seeded.ToList();
            _logger?.LogInformation("Seeded {Count} default roots.", _roots.Count);
            return _roots;
        }

        _roots = stored.ToList();
        _logger?.LogInformation("Loaded {Count} roots.", _roots.Count);
        return _roots;
    }

    public IReadOnlyList<string> SetRoots(IEnumerable<string> paths)
    {
        ArgumentNullException.ThrowIfNull(paths);

        var cleaned = Clean(paths);

        var added = cleaned
            .Except(_roots, StringComparer.OrdinalIgnoreCase)
            .ToList();
        var removed = _roots
            .Except(cleaned, StringComparer.OrdinalIgnoreCase)
            .ToList();

        _repository.SaveAll(cleaned);
        _roots = cleaned.ToList();

        if (added.Count > 0 || removed.Count > 0)
        {
            _logger?.LogInformation(
                "Roots changed: +{Added} -{Removed}.",
                added.Count,
                removed.Count);
            Changed?.Invoke(this, new RootsChangedEventArgs(added, removed));
        }

        return _roots;
    }

    /// <summary>
    /// Resolves profile-relative names, drops missing folders, forbidden locations and
    /// duplicates. The order of the input is preserved.
    /// </summary>
    private IReadOnlyList<string> Clean(IEnumerable<string> paths)
    {
        var profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        var result = new List<string>();

        foreach (var raw in paths)
        {
            var resolved = Resolve(raw, profile);
            if (resolved is null)
            {
                _logger?.LogDebug("Root skipped: {Root}", raw);
                continue;
            }

            if (result.Contains(resolved, StringComparer.OrdinalIgnoreCase))
            {
                continue;
            }

            result.Add(resolved);
        }

        return result;
    }

    private string? Resolve(string? raw, string profile)
    {
        if (string.IsNullOrWhiteSpace(raw))
        {
            return null;
        }

        var candidate = Path.IsPathRooted(raw)
            ? raw
            : Path.Combine(profile, raw);

        string full;
        try
        {
            full = Path.GetFullPath(candidate).TrimEnd('\\');
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        {
            return null;
        }

        if (_guard.IsForbidden(full))
        {
            _logger?.LogWarning("Root rejected by PathGuard: {Root}", full);
            return null;
        }

        return Directory.Exists(full) ? full : null;
    }
}
