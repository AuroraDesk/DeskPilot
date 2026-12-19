using DeskPilot.Core.Search;

namespace DeskPilot.Search;

/// <summary>
/// Result of evaluating one candidate against a query.
/// </summary>
public sealed record ScoreResult(int Score, MatchKind Match, IReadOnlyList<MatchRange> Highlights);

/// <summary>
/// Ranks search candidates. The rules are deliberately simple and deterministic so that
/// they can be covered by unit tests:
/// <list type="bullet">
///   <item>exact match — 1000</item>
///   <item>prefix match — 500</item>
///   <item>word-prefix match — 300</item>
///   <item>substring match — 100</item>
/// </list>
/// On top of the base score a usage bonus (at most 100) and a freshness bonus
/// (at most 50) are added.
/// </summary>
public static class SearchScorer
{
    public const int ExactScore = 1000;
    public const int PrefixScore = 500;
    public const int WordPrefixScore = 300;
    public const int SubstringScore = 100;

    public const int MaxUsageBonus = 100;
    public const int UsageBonusPerLaunch = 2;

    public const int FreshnessToday = 50;
    public const int FreshnessWeek = 35;
    public const int FreshnessMonth = 15;

    /// <summary>Characters that separate words inside a display name.</summary>
    private static readonly char[] WordSeparators = [' ', '-', '_', '.', '(', ')', '[', ']', ',', '/', '\\', ':', '+'];

    /// <summary>
    /// Evaluates one candidate. Returns <c>null</c> when the query does not match at all.
    /// </summary>
    public static ScoreResult? Evaluate(
        string? query,
        string? name,
        int useCount,
        DateTimeOffset? lastUsedUtc,
        DateTimeOffset now)
    {
        if (string.IsNullOrWhiteSpace(query) || string.IsNullOrWhiteSpace(name))
        {
            return null;
        }

        var q = query.Trim().ToLowerInvariant();
        var n = name.ToLowerInvariant();

        int baseScore;
        MatchKind kind;
        IReadOnlyList<MatchRange> highlights;

        if (n == q)
        {
            baseScore = ExactScore;
            kind = MatchKind.Exact;
            highlights = FindAllRanges(n, q);
        }
        else if (n.StartsWith(q, StringComparison.Ordinal))
        {
            baseScore = PrefixScore;
            kind = MatchKind.Prefix;
            highlights = FindAllRanges(n, q);
        }
        else if (IndexOfWordPrefix(n, q) >= 0)
        {
            baseScore = WordPrefixScore;
            kind = MatchKind.WordPrefix;
            highlights = FindAllRanges(n, q);
        }
        else if (n.Contains(q, StringComparison.Ordinal))
        {
            baseScore = SubstringScore;
            kind = MatchKind.Substring;
            highlights = FindAllRanges(n, q);
        }
        else
        {
            // No direct match: fall back to the transliteration key so a query in the other
            // script can still match. This is deliberately ranked as a weak substring match
            // and produces no highlight ranges, because mapping the match back onto the
            // original script would be ambiguous.
            var latin = Transliteration.ToLatinKey(name);
            if (latin.Length > 0 && latin.Contains(Transliteration.ToLatinKey(query), StringComparison.Ordinal))
            {
                baseScore = SubstringScore;
                kind = MatchKind.Substring;
                highlights = [];
            }
            else
            {
                return null;
            }
        }

        var score = baseScore
                    + UsageBonus(useCount)
                    + FreshnessBonus(lastUsedUtc, now);

        return new ScoreResult(score, kind, highlights);
    }

    /// <summary>Bonus for frequently used entries, capped at <see cref="MaxUsageBonus"/>.</summary>
    public static int UsageBonus(int useCount)
    {
        if (useCount <= 0)
        {
            return 0;
        }

        return Math.Min(useCount * UsageBonusPerLaunch, MaxUsageBonus);
    }

    /// <summary>Bonus for recently used entries.</summary>
    public static int FreshnessBonus(DateTimeOffset? lastUsedUtc, DateTimeOffset now)
    {
        if (lastUsedUtc is not { } lastUsed)
        {
            return 0;
        }

        var age = now - lastUsed;
        if (age < TimeSpan.Zero)
        {
            // A future timestamp still counts as "fresh".
            return FreshnessToday;
        }

        if (age <= TimeSpan.FromDays(1))
        {
            return FreshnessToday;
        }

        if (age <= TimeSpan.FromDays(7))
        {
            return FreshnessWeek;
        }

        if (age <= TimeSpan.FromDays(30))
        {
            return FreshnessMonth;
        }

        return 0;
    }

    /// <summary>
    /// Returns the index of the first occurrence of <paramref name="query"/> that starts a
    /// word (i.e. follows a separator), or -1. The very start of the string is excluded
    /// because it is already covered by the prefix rule.
    /// </summary>
    private static int IndexOfWordPrefix(string name, string query)
    {
        var from = 1;
        while (from < name.Length)
        {
            var index = name.IndexOf(query, from, StringComparison.Ordinal);
            if (index < 0)
            {
                return -1;
            }

            if (Array.IndexOf(WordSeparators, name[index - 1]) >= 0)
            {
                return index;
            }

            from = index + 1;
        }

        return -1;
    }

    /// <summary>All non-overlapping occurrences of the query, used for highlighting.</summary>
    private static List<MatchRange> FindAllRanges(string name, string query)
    {
        var ranges = new List<MatchRange>();
        var from = 0;

        while (from <= name.Length - query.Length)
        {
            var index = name.IndexOf(query, from, StringComparison.Ordinal);
            if (index < 0)
            {
                break;
            }

            ranges.Add(new MatchRange(index, query.Length));
            from = index + query.Length;
        }

        return ranges;
    }
}
