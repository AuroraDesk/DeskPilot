using System.Diagnostics;
using DeskPilot.Core.Models;
using DeskPilot.Core.Search;
using DeskPilot.Search.Providers;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the file provider: the ranking rules applied to file names, and the cost of a
/// query against a large index.
/// </summary>
public sealed class FilesSearchProviderTests : IDisposable
{
    private readonly TestDatabase _db = new();
    private readonly FilesSearchProvider _provider;

    public FilesSearchProviderTests()
    {
        _provider = new FilesSearchProvider(_db.Items);
    }

    [Fact]
    public async Task ExactName_WinsWithTheHighestMatchKind()
    {
        Seed("report.txt");

        var results = await _provider.SearchAsync("report.txt", 10);

        var best = Assert.Single(results);
        Assert.Equal(MatchKind.Exact, best.Match);
        Assert.Equal(1000, best.Score);
    }

    [Fact]
    public async Task Prefix_BeatsSubstring()
    {
        Seed("report.txt", "my-report.txt");

        var results = await _provider.SearchAsync("rep", 10);

        Assert.Equal(2, results.Count);
        Assert.Equal(MatchKind.Prefix, results[0].Match);
        Assert.Equal("report.txt", results[0].Item.Name);
    }

    [Fact]
    public async Task WordPrefix_MatchesAfterASeparator()
    {
        Seed("my-report.txt");

        var results = await _provider.SearchAsync("rep", 10);

        var hit = Assert.Single(results);
        Assert.Equal(MatchKind.WordPrefix, hit.Match);
    }

    [Fact]
    public async Task Substring_MatchesInsideAWord()
    {
        Seed("annualreport.txt");

        var results = await _provider.SearchAsync("rep", 10);

        var hit = Assert.Single(results);
        Assert.Equal(MatchKind.Substring, hit.Match);
    }

    [Fact]
    public async Task NoMatch_ReturnsNothing()
    {
        Seed("report.txt");

        Assert.Empty(await _provider.SearchAsync("zzz", 10));
    }

    [Fact]
    public async Task Search_IsCaseInsensitive()
    {
        Seed("Report.txt");

        var results = await _provider.SearchAsync("REPORT", 10);

        Assert.Single(results);
    }

    [Fact]
    public async Task Highlights_CoverEveryOccurrenceOfTheQuery()
    {
        Seed("report-report.txt");

        var results = await _provider.SearchAsync("report", 10);

        var hit = Assert.Single(results);
        Assert.Equal(2, hit.Highlights.Count);
        Assert.Equal(new MatchRange(0, 6), hit.Highlights[0]);
        Assert.Equal(new MatchRange(7, 6), hit.Highlights[1]);
    }

    [Fact]
    public async Task Limit_CapsTheResultCount()
    {
        Seed("a1.txt", "a2.txt", "a3.txt", "a4.txt", "a5.txt");

        var results = await _provider.SearchAsync("a", 3);

        Assert.Equal(3, results.Count);
    }

    [Fact]
    public async Task Search_OverTenThousandItems_StaysFast()
    {
        var items = new List<SearchItem>(12_000);

        for (var i = 0; i < 12_000; i++)
        {
            var name = $"document-{i:D5}.txt";
            items.Add(new SearchItem
            {
                Kind = ItemKind.File,
                Path = $@"C:\Users\Me\Documents\{name}",
                Name = name,
                NameLower = name.ToLowerInvariant(),
                Ext = ".txt"
            });
        }

        _db.Items.UpsertRange(items);
        _provider.Invalidate();

        var stopwatch = Stopwatch.StartNew();
        var results = await _provider.SearchAsync("document-012", 30);
        stopwatch.Stop();

        Assert.Equal(30, results.Count);
        Assert.True(
            stopwatch.ElapsedMilliseconds < 2000,
            $"A query over 12k items took {stopwatch.ElapsedMilliseconds} ms.");
    }

    private void Seed(params string[] names)
    {
        var items = names.Select(name => new SearchItem
        {
            Kind = ItemKind.File,
            Path = $@"C:\Users\Me\Documents\{name}",
            Name = name,
            NameLower = name.ToLowerInvariant(),
            Ext = Path.GetExtension(name)
        }).ToList();

        _db.Items.UpsertRange(items);
        _provider.Invalidate();
    }

    public void Dispose() => _db.Dispose();
}
