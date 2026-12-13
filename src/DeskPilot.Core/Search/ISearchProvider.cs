namespace DeskPilot.Core.Search;

/// <summary>
/// A source of ranked search results, e.g. Start Menu apps or indexed folders.
/// </summary>
public interface ISearchProvider
{
    /// <summary>Stable identifier, used for diagnostics and ordering.</summary>
    string Name { get; }

    /// <summary>
    /// Returns at most <paramref name="limit"/> results ordered by descending score.
    /// </summary>
    Task<IReadOnlyList<SearchResult>> SearchAsync(
        string query,
        int limit,
        CancellationToken cancellationToken = default);
}
