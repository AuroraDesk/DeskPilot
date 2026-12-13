using System.Collections.Concurrent;
using System.IO;
using DeskPilot.Core.Models;
using DeskPilot.Core.Services;
using DeskPilot.Data.Repositories;
using Microsoft.Extensions.Logging;

namespace DeskPilot.Indexing;

/// <summary>
/// Indexes the files inside the watched folders and keeps them in sync using
/// <see cref="FileSystemWatcher"/> with a 500 ms debounce.
/// </summary>
/// <remarks>
/// Only files whose extension is in the configured set are indexed, and a handful of
/// well-known noise directories are skipped. Every file system call is guarded: a folder the
/// user cannot read must never break the index.
/// </remarks>
public sealed class FolderIndexer : IFolderIndexer, IDisposable
{
    /// <summary>Quiet period after the last file system event before the index is touched.</summary>
    public static readonly TimeSpan Debounce = TimeSpan.FromMilliseconds(500);

    /// <summary>Hard ceiling so a runaway folder cannot exhaust memory.</summary>
    public const int MaxIndexedFiles = 200_000;

    private static readonly string[] SkippedDirectories =
    [
        ".git", ".svn", ".hg", "node_modules", "bin", "obj", ".vs", "$RECYCLE.BIN"
    ];

    private readonly ItemsRepository _items;
    private readonly IRootsProvider _roots;
    private readonly ILogger<FolderIndexer>? _logger;
    private readonly ConcurrentDictionary<string, byte> _pending = new(StringComparer.OrdinalIgnoreCase);
    private readonly List<FileSystemWatcher> _watchers = [];
    private readonly SemaphoreSlim _applyGate = new(1, 1);

    private Timer? _debounceTimer;
    private HashSet<string> _extensions = new(StringComparer.OrdinalIgnoreCase);
    private IReadOnlyList<string> _currentRoots = [];
    private bool _disposed;

    public FolderIndexer(
        ItemsRepository items,
        IRootsProvider roots,
        IReadOnlyList<string> extensions,
        ILogger<FolderIndexer>? logger = null)
    {
        ArgumentNullException.ThrowIfNull(items);
        ArgumentNullException.ThrowIfNull(roots);

        _items = items;
        _roots = roots;
        _logger = logger;
        SetExtensions(extensions);
    }

    public event EventHandler? IndexChanged;

    /// <summary>Replaces the extension filter without re-indexing; the next scan picks it up.</summary>
    public void SetExtensions(IReadOnlyList<string> extensions)
    {
        ArgumentNullException.ThrowIfNull(extensions);

        _extensions = extensions
            .Where(ext => !string.IsNullOrWhiteSpace(ext))
            .Select(NormalizeExtension)
            .ToHashSet(StringComparer.OrdinalIgnoreCase);
    }

    public async Task<int> RebuildAsync(CancellationToken cancellationToken = default)
    {
        var roots = _roots.Roots.ToList();
        _currentRoots = roots;

        var collected = new List<SearchItem>();
        var paths = new List<string>();

        await Task.Run(
            () =>
            {
                foreach (var root in roots)
                {
                    cancellationToken.ThrowIfCancellationRequested();
                    ScanRoot(root, collected, paths, cancellationToken);
                }
            },
            cancellationToken).ConfigureAwait(false);

        _items.UpsertRange(collected);
        var removed = _items.DeleteMissing(ItemKind.File, paths);

        _logger?.LogInformation(
            "Files indexed: {Count} in {Roots} roots, {Removed} stale entries removed.",
            collected.Count,
            roots.Count,
            removed);

        IndexChanged?.Invoke(this, EventArgs.Empty);
        return collected.Count;
    }

    public void StartWatching()
    {
        StopWatching();

        _currentRoots = _roots.Roots.ToList();

        foreach (var root in _currentRoots)
        {
            if (!Directory.Exists(root))
            {
                continue;
            }

            try
            {
                var watcher = new FileSystemWatcher(root)
                {
                    IncludeSubdirectories = true,
                    NotifyFilter = NotifyFilters.FileName
                                   | NotifyFilters.DirectoryName
                                   | NotifyFilters.LastWrite
                                   | NotifyFilters.Size,
                    InternalBufferSize = 64 * 1024,
                    EnableRaisingEvents = true
                };

                watcher.Created += OnChanged;
                watcher.Changed += OnChanged;
                watcher.Deleted += OnChanged;
                watcher.Renamed += OnRenamed;
                watcher.Error += OnWatcherError;

                _watchers.Add(watcher);
            }
            catch (Exception ex) when (ex is ArgumentException or IOException or UnauthorizedAccessException)
            {
                _logger?.LogWarning(ex, "Cannot watch {Root}.", root);
            }
        }

        _debounceTimer ??= new Timer(OnDebounceElapsed);
        _logger?.LogInformation("Watching {Count} roots.", _watchers.Count);
    }

    public void StopWatching()
    {
        foreach (var watcher in _watchers)
        {
            try
            {
                watcher.EnableRaisingEvents = false;
                watcher.Created -= OnChanged;
                watcher.Changed -= OnChanged;
                watcher.Deleted -= OnChanged;
                watcher.Renamed -= OnRenamed;
                watcher.Error -= OnWatcherError;
                watcher.Dispose();
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                _logger?.LogDebug(ex, "Watcher dispose failed.");
            }
        }

        _watchers.Clear();
        _pending.Clear();
    }

    /// <summary>
    /// Applies the queued file system events to the index. Public so that tests can drive it
    /// deterministically without waiting for the timer.
    /// </summary>
    public async Task<int> ApplyPendingAsync(CancellationToken cancellationToken = default)
    {
        if (_pending.IsEmpty)
        {
            return 0;
        }

        var batch = new List<string>();
        foreach (var key in _pending.Keys)
        {
            if (_pending.TryRemove(key, out _))
            {
                batch.Add(key);
            }
        }

        if (batch.Count == 0)
        {
            return 0;
        }

        await _applyGate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            var upserts = new List<SearchItem>();
            var deletions = new List<string>();

            foreach (var path in batch)
            {
                cancellationToken.ThrowIfCancellationRequested();

                if (IsInsideSkippedDirectory(path))
                {
                    // Never index noise folders, even if an event slipped through.
                    continue;
                }

                if (IsIndexable(path))
                {
                    upserts.Add(CreateItem(path));
                }
                else
                {
                    deletions.Add(path);
                }
            }

            if (upserts.Count > 0)
            {
                _items.UpsertRange(upserts);
            }

            if (deletions.Count > 0)
            {
                _items.DeleteByPaths(ItemKind.File, deletions);
            }

            _logger?.LogDebug(
                "Applied {Upserts} upserts and {Deletions} deletions.",
                upserts.Count,
                deletions.Count);

            IndexChanged?.Invoke(this, EventArgs.Empty);
            return upserts.Count + deletions.Count;
        }
        finally
        {
            _applyGate.Release();
        }
    }

    private void OnChanged(object sender, FileSystemEventArgs e) => Enqueue(e.FullPath);

    /// <summary>
    /// Queues a path for the next <see cref="ApplyPendingAsync"/> without arming the debounce
    /// timer. Used by the watcher internally and by tests that need a deterministic step.
    /// </summary>
    public void QueueChange(string path)
    {
        if (string.IsNullOrEmpty(path) || IsInsideSkippedDirectory(path))
        {
            return;
        }

        _pending[path] = 0;
    }

    private void OnRenamed(object sender, RenamedEventArgs e)
    {
        // The old path is gone, the new one must be indexed.
        Enqueue(e.OldFullPath);
        Enqueue(e.FullPath);
    }

    private void OnWatcherError(object sender, ErrorEventArgs e)
    {
        // A buffer overflow means we missed events; fall back to a full rescan.
        _logger?.LogWarning(e.GetException(), "File watcher error, scheduling a full rescan.");
        _pending["\0full-rescan"] = 0;
        Schedule();
    }

    private void Enqueue(string path)
    {
        if (string.IsNullOrEmpty(path) || IsInsideSkippedDirectory(path))
        {
            return;
        }

        QueueChange(path);
        Schedule();
    }
    private void Schedule()
    {
        _debounceTimer ??= new Timer(OnDebounceElapsed);
        _debounceTimer.Change(Debounce, Timeout.InfiniteTimeSpan);
    }

    private async void OnDebounceElapsed(object? state)
    {
        try
        {
            if (_pending.TryRemove("\0full-rescan", out _))
            {
                await RebuildAsync().ConfigureAwait(false);
                return;
            }

            await ApplyPendingAsync().ConfigureAwait(false);
        }
        catch (Exception ex) when (ex is not OperationCanceledException)
        {
            _logger?.LogError(ex, "Applying file index changes failed.");
        }
    }

    private void ScanRoot(string root, List<SearchItem> items, List<string> paths, CancellationToken token)
    {
        var options = new EnumerationOptions
        {
            RecurseSubdirectories = true,
            IgnoreInaccessible = true,
            AttributesToSkip = FileAttributes.System | FileAttributes.ReparsePoint,
            MatchType = MatchType.Simple,
            ReturnSpecialDirectories = false
        };

        try
        {
            foreach (var file in Directory.EnumerateFiles(root, "*", options))
            {
                token.ThrowIfCancellationRequested();

                if (items.Count >= MaxIndexedFiles)
                {
                    _logger?.LogWarning(
                        "Reached the {Limit} file ceiling; the rest of {Root} is not indexed.",
                        MaxIndexedFiles,
                        root);
                    return;
                }

                if (!IsIndexable(file) || IsInsideSkippedDirectory(file))
                {
                    continue;
                }

                items.Add(CreateItem(file));
                paths.Add(file);
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or DirectoryNotFoundException)
        {
            _logger?.LogWarning(ex, "Scanning {Root} failed.", root);
        }
    }

    private bool IsIndexable(string path)
    {
        if (string.IsNullOrWhiteSpace(path) || !File.Exists(path))
        {
            return false;
        }

        var extension = Path.GetExtension(path);
        return extension.Length > 0 && _extensions.Contains(extension);
    }

    private bool IsInsideSkippedDirectory(string path)
    {
        foreach (var segment in path.Split(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar))
        {
            if (Array.IndexOf(SkippedDirectories, segment) >= 0)
            {
                return true;
            }
        }

        return false;
    }

    private static SearchItem CreateItem(string path)
    {
        var name = Path.GetFileName(path);
        var extension = Path.GetExtension(path);

        return new SearchItem
        {
            Kind = ItemKind.File,
            Path = path,
            Name = name,
            NameLower = name.ToLowerInvariant(),
            Ext = extension,
            LastUsedUtc = null,
            UseCount = 0
        };
    }

    private static string NormalizeExtension(string extension)
        => extension.StartsWith('.') ? extension : "." + extension;

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        StopWatching();
        _debounceTimer?.Dispose();
        _debounceTimer = null;
        _applyGate.Dispose();
    }
}
