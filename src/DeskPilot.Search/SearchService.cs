using DeskPilot.Core.Search;

namespace DeskPilot.Search;

/// <summary>
/// Queries every registered provider and merges the results into a single ranked list.
/// The Windows Search provider is treated as the primary source, so hits that cover the whole
/// PC (desktop and shortcuts included) come before the local index results; the local
/// providers then fill in whatever the system index did not return.
/// </summary>
public sealed class SearchService
{
    /// <summary>Name of the provider backed by the Windows Search index.</summary>
    public const string WindowsSearchProviderName = "windows-index";

    private readonly IReadOnlyList<ISearchProvider> _providers;

    public SearchService(IEnumerable<ISearchProvider> providers)
    {
        ArgumentNullException.ThrowIfNull(providers);

        var all = providers.ToList();
        var system = all.FirstOrDefault(IsWindowsSearch);
        var rest = all.Where(p => !ReferenceEquals(p, system)).ToList();

        _providers = system is null ? rest : new[] { system }.Concat(rest).ToList();
    }

    public IReadOnlyList<ISearchProvider> Providers => _providers;

    /// <summary>
    /// Runs all providers in parallel and returns the best <paramref name="limit"/> hits.
    /// A failing provider is skipped instead of failing the whole query. Windows Search
    /// results keep their leading position; local results are appended and de-duplicated.
    /// </summary>
    public async Task<IReadOnlyList<SearchResult>> SearchAsync(
        string query,
        int limit,
        CancellationToken cancellationToken = default)
    {
        if (string.IsNullOrWhiteSpace(query) || limit <= 0)
        {
            return [];
        }

        var tasks = _providers
            .Select(provider => SafeSearchAsync(provider, query, limit, cancellationToken))
            .ToList();

        var batches = await Task.WhenAll(tasks).ConfigureAwait(false);

        // Position 0 is the Windows Search provider when it is registered; keeping it first
        // means whole-PC hits (explorer, desktop, shortcuts) lead the result list.
        var systemBatch = batches.Length > 0 && IsWindowsSearch(_providers[0])
            ? batches[0]
            : [];

        var localBatches = IsWindowsSearch(_providers[0])
            ? batches.Skip(1)
            : (IEnumerable<IReadOnlyList<SearchResult>>)batches;

        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var merged = new List<SearchResult>(limit);

        foreach (var result in Ordered(systemBatch))
        {
            if (seen.Add(result.Item.Path))
            {
                merged.Add(result);
            }
        }

        foreach (var batch in localBatches)
        {
            foreach (var result in Ordered(batch))
            {
                if (seen.Add(result.Item.Path))
                {
                    merged.Add(result);
                }
            }
        }

        return merged.Take(limit).ToList();
    }

    private static IEnumerable<SearchResult> Ordered(IReadOnlyList<SearchResult> batch)
        => batch
            .OrderByDescending(r => r.Score)
            .ThenBy(r => r.Item.Name, StringComparer.CurrentCultureIgnoreCase);

    private static bool IsWindowsSearch(ISearchProvider provider)
        => string.Equals(provider.Name, WindowsSearchProviderName, StringComparison.OrdinalIgnoreCase);

    private static async Task<IReadOnlyList<SearchResult>> SafeSearchAsync(
        ISearchProvider provider,
        string query,
        int limit,
        CancellationToken cancellationToken)
    {
        try
        {
            return await provider.SearchAsync(query, limit, cancellationToken).ConfigureAwait(false);
        }
        catch (OperationCanceledException)
        {
            throw;
        }
        catch (Exception)
        {
            // One broken provider must not break the search.
            return [];
        }
    }
}