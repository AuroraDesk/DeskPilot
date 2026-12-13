using DeskPilot.Core.Search;

namespace DeskPilot.Search;

/// <summary>
/// Queries every registered provider and merges the results into a single ranked list.
/// </summary>
public sealed class SearchService
{
    private readonly IReadOnlyList<ISearchProvider> _providers;

    public SearchService(IEnumerable<ISearchProvider> providers)
    {
        ArgumentNullException.ThrowIfNull(providers);
        _providers = providers.ToList();
    }

    public IReadOnlyList<ISearchProvider> Providers => _providers;

    /// <summary>
    /// Runs all providers in parallel and returns the best <paramref name="limit"/> hits.
    /// A failing provider is skipped instead of failing the whole query.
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

        return batches
            .SelectMany(batch => batch)
            .OrderByDescending(r => r.Score)
            .ThenBy(r => r.Item.Name, StringComparer.CurrentCultureIgnoreCase)
            .Take(limit)
            .ToList();
    }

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
            // One broken provider must not break the palette.
            return [];
        }
    }
}
