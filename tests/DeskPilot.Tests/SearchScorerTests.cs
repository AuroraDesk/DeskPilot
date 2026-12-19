using DeskPilot.Core.Search;
using DeskPilot.Search;
using Xunit;

namespace DeskPilot.Tests;

public sealed class SearchScorerTests
{
    private static readonly DateTimeOffset Now = new(2026, 12, 13, 12, 0, 0, TimeSpan.Zero);

    [Fact]
    public void ExactMatch_ScoresHighest()
    {
        var result = SearchScorer.Evaluate("notepad", "Notepad", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(MatchKind.Exact, result!.Match);
        Assert.Equal(SearchScorer.ExactScore, result.Score);
    }

    [Fact]
    public void PrefixMatch_IsSecondBest()
    {
        var result = SearchScorer.Evaluate("note", "Notepad", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(MatchKind.Prefix, result!.Match);
        Assert.Equal(SearchScorer.PrefixScore, result.Score);
    }

    [Fact]
    public void WordPrefixMatch_IsThird()
    {
        var result = SearchScorer.Evaluate("paint", "Microsoft Paint", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(MatchKind.WordPrefix, result!.Match);
        Assert.Equal(SearchScorer.WordPrefixScore, result.Score);
    }

    [Fact]
    public void SubstringMatch_IsLowest()
    {
        var result = SearchScorer.Evaluate("pad", "Notepad", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(MatchKind.Substring, result!.Match);
        Assert.Equal(SearchScorer.SubstringScore, result.Score);
    }

    [Fact]
    public void NoMatch_ReturnsNull()
    {
        Assert.Null(SearchScorer.Evaluate("zzz", "Notepad", 0, null, Now));
    }

    [Theory]
    [InlineData("")]
    [InlineData("   ")]
    [InlineData(null)]
    public void EmptyQuery_ReturnsNull(string? query)
    {
        Assert.Null(SearchScorer.Evaluate(query, "Notepad", 0, null, Now));
    }

    [Fact]
    public void Match_IsCaseInsensitive()
    {
        var result = SearchScorer.Evaluate("NOTEPAD", "notepad", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(MatchKind.Exact, result!.Match);
    }

    [Fact]
    public void ExactMatch_RanksAbovePrefix_EvenWithUsageBonus()
    {
        var exact = SearchScorer.Evaluate("note", "Note", 0, null, Now);
        var prefix = SearchScorer.Evaluate("note", "Notepad", 50, Now, Now);

        Assert.NotNull(exact);
        Assert.NotNull(prefix);
        Assert.True(exact!.Score > prefix!.Score);
    }

    [Theory]
    [InlineData(0, 0)]
    [InlineData(1, 2)]
    [InlineData(10, 20)]
    [InlineData(50, 100)]
    [InlineData(1000, 100)]
    public void UsageBonus_IsCappedAtMaximum(int useCount, int expected)
    {
        Assert.Equal(expected, SearchScorer.UsageBonus(useCount));
    }

    [Fact]
    public void UsageBonus_IsNegativeSafe()
    {
        Assert.Equal(0, SearchScorer.UsageBonus(-5));
    }

    [Fact]
    public void FreshnessBonus_PrefersRecentItems()
    {
        var today = SearchScorer.FreshnessBonus(Now.AddHours(-2), Now);
        var week = SearchScorer.FreshnessBonus(Now.AddDays(-3), Now);
        var month = SearchScorer.FreshnessBonus(Now.AddDays(-20), Now);
        var old = SearchScorer.FreshnessBonus(Now.AddDays(-200), Now);
        var never = SearchScorer.FreshnessBonus(null, Now);

        Assert.Equal(SearchScorer.FreshnessToday, today);
        Assert.Equal(SearchScorer.FreshnessWeek, week);
        Assert.Equal(SearchScorer.FreshnessMonth, month);
        Assert.Equal(0, old);
        Assert.Equal(0, never);

        Assert.True(today > week);
        Assert.True(week > month);
    }

    [Fact]
    public void Highlights_CoverEveryOccurrence()
    {
        var result = SearchScorer.Evaluate("a", "Banana", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(3, result!.Highlights.Count);
        Assert.All(result.Highlights, range =>
        {
            Assert.Equal(1, range.Length);
            Assert.InRange(range.Start, 1, 5);
        });
    }

    [Fact]
    public void Highlights_AreLowercaseIndicesOfTheName()
    {
        var result = SearchScorer.Evaluate("pa", "NotePAD", 0, null, Now);

        Assert.NotNull(result);
        var range = Assert.Single(result!.Highlights);
        Assert.Equal(4, range.Start);
        Assert.Equal(2, range.Length);
    }

    [Fact]
    public void WordPrefix_RequiresSeparatorBeforeMatch()
    {
        // "pad" is inside "Notepad" but not at a word boundary and not at the start.
        var result = SearchScorer.Evaluate("pad", "Note pad", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(MatchKind.WordPrefix, result!.Match);
    }

    [Fact]
    public void Score_IsSumOfBaseUsageAndFreshness()
    {
        var result = SearchScorer.Evaluate("notepad", "Notepad", 10, Now.AddDays(-1), Now);

        Assert.NotNull(result);
        Assert.Equal(
            SearchScorer.ExactScore + SearchScorer.UsageBonus(10) + SearchScorer.FreshnessToday,
            result!.Score);
    }

    [Fact]
    public void LatinQuery_MatchesCyrillicName()
    {
        var result = SearchScorer.Evaluate("privet", "Привет", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(MatchKind.Substring, result!.Match);
    }

    [Fact]
    public void CyrillicQuery_MatchesLatinName()
    {
        var result = SearchScorer.Evaluate("привет", "Privet", 0, null, Now);

        Assert.NotNull(result);
        Assert.Equal(MatchKind.Substring, result!.Match);
    }

    [Fact]
    public void TransliterationMatch_ProducesNoHighlights()
    {
        var result = SearchScorer.Evaluate("privet", "Привет", 0, null, Now);

        Assert.NotNull(result);
        Assert.Empty(result!.Highlights);
    }
}
