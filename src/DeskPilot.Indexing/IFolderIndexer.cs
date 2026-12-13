namespace DeskPilot.Indexing;

/// <summary>
/// Keeps the file index for the watched folders up to date: an initial full scan followed
/// by incremental updates driven by <see cref="System.IO.FileSystemWatcher"/>.
/// </summary>
public interface IFolderIndexer
{
    /// <summary>Full rescan of every root. Returns the number of indexed files.</summary>
    Task<int> RebuildAsync(CancellationToken cancellationToken = default);

    /// <summary>
    /// Raised after the index changed, either because of a rescan or a watched file event.
    /// Handlers should drop any in-memory snapshot of the items.
    /// </summary>
    event EventHandler? IndexChanged;

    /// <summary>Starts watching the configured roots. Safe to call more than once.</summary>
    void StartWatching();

    /// <summary>Stops watching and releases the watchers.</summary>
    void StopWatching();
}
