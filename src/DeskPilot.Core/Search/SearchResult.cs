namespace DeskPilot.Core.Search;

/// <summary>
/// How the query matched the candidate name. Ordered from strongest to weakest.
/// </summary>
public enum MatchKind
{
    None = 0,
    Substring = 1,
    WordPrefix = 2,
    Prefix = 3,
    Exact = 4
}

/// <summary>
/// A contiguous slice of the display name that matched the query, used for highlighting.
/// </summary>
public readonly record struct MatchRange(int Start, int Length)
{
    public int End => Start + Length;
}

/// <summary>
/// One ranked search hit.
/// </summary>
public sealed record SearchResult
{
    public required Models.SearchItem Item { get; init; }

    /// <summary>Final ranking score; higher is better.</summary>
    public required int Score { get; init; }

    public required MatchKind Match { get; init; }

    /// <summary>Ranges of <see cref="Models.SearchItem.Name"/> to highlight.</summary>
    public IReadOnlyList<MatchRange> Highlights { get; init; } = [];
}
