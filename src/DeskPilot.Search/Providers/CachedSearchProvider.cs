using DeskPilot.Core.Models;
using DeskPilot.Core.Search;
using DeskPilot.Data.Repositories;

namespace DeskPilot.Search.Providers;

/// <summary>
/// Base for providers that search one kind of indexed item. The full item list is cached in
/// memory after the first query; call <see cref="Invalidate"/> whenever the index changes.
/// </summary>
public abstract class CachedSearchProvider : ISearchProvider, IDisposable
{
    private readonly ItemsRepository _items;
    private readonly SemaphoreSlim _gate = new(1, 1);
    private IReadOnlyList<SearchItem>? _cache;
    private bool _disposed;

    protected CachedSearchProvider(ItemsRepository items)
    {
        ArgumentNullException.ThrowIfNull(items);
        _items = items;
    }

    /// <summary>Which rows this provider reads.</summary>
    protected abstract ItemKind Kind { get; }

    public abstract string Name { get; }

    /// <summary>Drops the in-memory snapshot so the next query re-reads the database.</summary>
    public void Invalidate() => _cache = null;

    public async Task<IReadOnlyList<SearchResult>> SearchAsync(
        string query,
        int limit,
        CancellationToken cancellationToken = default)
    {
        if (string.IsNullOrWhiteSpace(query) || limit <= 0)
        {
            return [];
        }

        var items = await GetItemsAsync(cancellationToken).ConfigureAwait(false);
        var now = DateTimeOffset.UtcNow;

        var results = new List<SearchResult>();

        foreach (var item in items)
        {
            var score = SearchScorer.Evaluate(query, item.Name, item.UseCount, item.LastUsedUtc, now);
            if (score is null)
            {
                continue;
            }

            results.Add(new SearchResult
            {
                Item = item,
                Score = score.Score,
                Match = score.Match,
                Highlights = score.Highlights
            });
        }

        return results
            .OrderByDescending(r => r.Score)
            .ThenBy(r => r.Item.Name, StringComparer.CurrentCultureIgnoreCase)
            .Take(limit)
            .ToList();
    }

    private async Task<IReadOnlyList<SearchItem>> GetItemsAsync(CancellationToken cancellationToken)
    {
        var snapshot = _cache;
        if (snapshot is not null)
        {
            return snapshot;
        }

        await _gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            snapshot = _cache;
            if (snapshot is not null)
            {
                return snapshot;
            }

            snapshot = await Task.Run(() => _items.LoadAll(Kind), cancellationToken)
                .ConfigureAwait(false);
            _cache = snapshot;
            return snapshot;
        }
        finally
        {
            _gate.Release();
        }
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        _gate.Dispose();
        GC.SuppressFinalize(this);
    }
}
