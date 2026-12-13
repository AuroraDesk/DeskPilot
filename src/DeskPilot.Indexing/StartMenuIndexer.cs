using DeskPilot.Core.Models;
using DeskPilot.Data.Repositories;
using Microsoft.Extensions.Logging;

namespace DeskPilot.Indexing;

/// <summary>
/// Default <see cref="IStartMenuIndexer"/>. Walks the per-machine and per-user Start Menu
/// folders, collects <c>.lnk</c> files and stores them as <see cref="ItemKind.App"/> items.
/// </summary>
/// <remarks>
/// The shortcut file itself is stored as <see cref="SearchItem.Path"/>: it is unique and
/// Windows can launch a .lnk directly through ShellExecute. Resolving the target is only
/// needed for the "open containing folder" action.
/// </remarks>
public sealed class StartMenuIndexer : IStartMenuIndexer
{
    private readonly ItemsRepository _items;
    private readonly ILogger<StartMenuIndexer>? _logger;
    private readonly IReadOnlyList<string> _startMenuRoots;

    public StartMenuIndexer(
        ItemsRepository items,
        ILogger<StartMenuIndexer>? logger = null,
        IReadOnlyList<string>? startMenuRoots = null)
    {
        ArgumentNullException.ThrowIfNull(items);

        _items = items;
        _logger = logger;
        _startMenuRoots = startMenuRoots ?? GetDefaultRoots();
    }

    /// <summary>
    /// The two Start Menu program folders: all users and the current user.
    /// </summary>
    public static IReadOnlyList<string> GetDefaultRoots()
    {
        var roots = new List<string>(2);

        var common = Environment.GetFolderPath(Environment.SpecialFolder.CommonPrograms);
        if (!string.IsNullOrEmpty(common))
        {
            roots.Add(common);
        }

        var user = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
        if (!string.IsNullOrEmpty(user))
        {
            roots.Add(user);
        }

        return roots;
    }

    public event EventHandler? IndexChanged;

    public Task<int> RebuildAsync(CancellationToken cancellationToken = default)
        => Task.Run(() => Rebuild(cancellationToken), cancellationToken);

    private int Rebuild(CancellationToken cancellationToken)
    {
        var shortcuts = new List<string>();

        foreach (var root in _startMenuRoots)
        {
            if (!Directory.Exists(root))
            {
                _logger?.LogDebug("Start Menu root does not exist: {Root}", root);
                continue;
            }

            try
            {
                shortcuts.AddRange(Directory.EnumerateFiles(root, "*.lnk", SearchOption.AllDirectories));
            }
            catch (UnauthorizedAccessException ex)
            {
                _logger?.LogWarning(ex, "Access denied while scanning Start Menu root: {Root}", root);
            }
            catch (DirectoryNotFoundException ex)
            {
                _logger?.LogDebug(ex, "Start Menu root disappeared during scan: {Root}", root);
            }

            cancellationToken.ThrowIfCancellationRequested();
        }

        var items = shortcuts
            .Where(path => !string.IsNullOrWhiteSpace(path))
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .Select(CreateItem)
            .ToList();

        _items.UpsertRange(items);
        var removed = _items.DeleteMissing(ItemKind.App, shortcuts);

        _logger?.LogInformation(
            "Start Menu indexed: {Count} shortcuts, {Removed} stale entries removed.",
            items.Count,
            removed);

        IndexChanged?.Invoke(this, EventArgs.Empty);
        return items.Count;
    }

    private static SearchItem CreateItem(string shortcutPath)
    {
        var name = Path.GetFileNameWithoutExtension(shortcutPath);
        var ext = Path.GetExtension(shortcutPath).ToLowerInvariant();

        return new SearchItem
        {
            Kind = ItemKind.App,
            Path = shortcutPath,
            Name = name,
            NameLower = name.ToLowerInvariant(),
            Ext = ext
        };
    }
}
