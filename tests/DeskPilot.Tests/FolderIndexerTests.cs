using DeskPilot.Core.Services;
using DeskPilot.Indexing;
using DeskPilot.Core.Models;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the folder index: the initial scan, the extension filter, the skipped noise
/// directories and the incremental updates driven by queued file system events.
/// </summary>
public sealed class FolderIndexerTests : IDisposable
{
    private static readonly string[] Extensions = [".txt", ".md"];

    private readonly TestDatabase _db = new();
    private readonly string _root;
    private readonly StaticRoots _roots;
    private readonly FolderIndexer _indexer;

    public FolderIndexerTests()
    {
        _root = Path.Combine(_db.Directory, "root");
        Directory.CreateDirectory(_root);

        _roots = new StaticRoots(_root);
        _indexer = new FolderIndexer(_db.Items, _roots, Extensions);
    }

    [Fact]
    public async Task RebuildAsync_IndexesOnlyAllowedExtensions()
    {
        Write("a.txt");
        Write("b.log");
        Write("sub/c.md");
        Write("node_modules/d.txt");

        var count = await _indexer.RebuildAsync();

        Assert.Equal(2, count);

        var indexed = _db.Items.LoadAll(ItemKind.File);
        Assert.Equal(2, indexed.Count);
        Assert.Contains(indexed, i => i.Name == "a.txt");
        Assert.Contains(indexed, i => i.Name == "c.md");
        Assert.DoesNotContain(indexed, i => i.Name == "b.log");
        Assert.DoesNotContain(indexed, i => i.Name == "d.txt");
    }

    [Fact]
    public async Task RebuildAsync_RemovesEntriesThatDisappeared()
    {
        var file = Write("gone.txt");
        await _indexer.RebuildAsync();
        Assert.Single(_db.Items.LoadAll(ItemKind.File));

        File.Delete(file);
        var count = await _indexer.RebuildAsync();

        Assert.Equal(0, count);
        Assert.Empty(_db.Items.LoadAll(ItemKind.File));
    }

    [Fact]
    public async Task ApplyPendingAsync_AddsANewlyCreatedFile()
    {
        await _indexer.RebuildAsync();

        var file = Write("new.txt");
        _indexer.QueueChange(file);

        var applied = await _indexer.ApplyPendingAsync();

        Assert.Equal(1, applied);
        Assert.Contains(_db.Items.LoadAll(ItemKind.File), i => i.Path == file);
    }

    [Fact]
    public async Task ApplyPendingAsync_DropsADeletedFile()
    {
        var file = Write("doomed.txt");
        await _indexer.RebuildAsync();
        Assert.Single(_db.Items.LoadAll(ItemKind.File));

        File.Delete(file);
        _indexer.QueueChange(file);

        var applied = await _indexer.ApplyPendingAsync();

        Assert.Equal(1, applied);
        Assert.Empty(_db.Items.LoadAll(ItemKind.File));
    }

    [Fact]
    public async Task ApplyPendingAsync_ReplacesAnEntryWhenTheExtensionStopsMatching()
    {
        var file = Write("report.txt");
        await _indexer.RebuildAsync();
        Assert.Single(_db.Items.LoadAll(ItemKind.File));

        var renamed = Path.Combine(_root, "report.log");
        File.Move(file, renamed);

        _indexer.QueueChange(file);
        _indexer.QueueChange(renamed);
        await _indexer.ApplyPendingAsync();

        Assert.Empty(_db.Items.LoadAll(ItemKind.File));
    }

    [Fact]
    public async Task ApplyPendingAsync_IgnoresSkippedDirectories()
    {
        await _indexer.RebuildAsync();

        var noise = Write("obj/generated.txt");
        _indexer.QueueChange(noise);

        await _indexer.ApplyPendingAsync();

        Assert.Empty(_db.Items.LoadAll(ItemKind.File));
    }

    [Fact]
    public async Task RebuildAsync_RaisesIndexChanged()
    {
        Write("a.txt");
        var raised = 0;
        _indexer.IndexChanged += (_, _) => raised++;

        await _indexer.RebuildAsync();

        Assert.Equal(1, raised);
    }

    private string Write(string relativePath)
    {
        var path = Path.Combine(_root, relativePath.Replace('/', Path.DirectorySeparatorChar));
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, "test");
        return path;
    }

    public void Dispose()
    {
        _indexer.Dispose();
        _db.Dispose();
    }

    /// <summary>Minimal roots provider that returns a fixed list.</summary>
    private sealed class StaticRoots : IRootsProvider
    {
        public StaticRoots(params string[] roots) => Roots = roots;

        public IReadOnlyList<string> Roots { get; private set; }

        public event EventHandler<RootsChangedEventArgs>? Changed;

        public IReadOnlyList<string> SetRoots(IEnumerable<string> paths)
        {
            Roots = paths.ToList();
            Changed?.Invoke(this, RootsChangedEventArgs.Empty);
            return Roots;
        }

        public IReadOnlyList<string> Reload() => Roots;
    }
}
