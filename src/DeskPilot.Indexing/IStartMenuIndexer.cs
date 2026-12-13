using DeskPilot.Core.Models;

namespace DeskPilot.Indexing;

/// <summary>
/// Scans the Windows Start Menu and keeps the app index up to date.
/// </summary>
public interface IStartMenuIndexer
{
    /// <summary>
    /// Performs a full rescan: adds new shortcuts, refreshes existing ones and removes
    /// entries whose .lnk file no longer exists. Returns the number of indexed shortcuts.
    /// </summary>
    Task<int> RebuildAsync(CancellationToken cancellationToken = default);

    /// <summary>
    /// Raised after a successful rescan so that caches holding the app list can be dropped.
    /// </summary>
    event EventHandler? IndexChanged;
}
