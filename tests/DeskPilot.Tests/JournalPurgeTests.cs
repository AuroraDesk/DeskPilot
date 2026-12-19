using Xunit;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the journal retention: rows that are already undone and older than a cutoff are
/// purged, while active rows and recent undone rows are kept, so undo is never lost.
/// </summary>
public sealed class JournalPurgeTests : IDisposable
{
    private readonly TestDatabase _db = new();

    [Fact]
    public void PurgeUndoneOlderThan_RemovesOnlyOldUndoneRows()
    {
        var now = DateTimeOffset.UtcNow;
        var cutoff = now.AddDays(-5).ToUnixTimeSeconds();

        _db.Journal.Append(null, "move", "old.src", "old.dst", now.AddDays(-40));
        _db.Journal.Append(null, "move", "recent.src", "recent.dst", now.AddDays(-2));

        // Mark both undone; the first is old, the second is recent.
        foreach (var entry in _db.Journal.LoadActive())
        {
            _db.Journal.MarkUndone(entry.Id);
        }

        var removed = _db.Journal.PurgeUndoneOlderThan(cutoff);

        Assert.Equal(1, removed);

        var remaining = _db.Journal.LoadRecent();
        Assert.Single(remaining);
        Assert.Equal("recent.src", Assert.Single(remaining).Src);
    }

    [Fact]
    public void PurgeUndoneOlderThan_KeepsActiveRowsRegardlessOfAge()
    {
        var now = DateTimeOffset.UtcNow;
        _db.Journal.Append(null, "move", "old-active.src", "old-active.dst", now.AddDays(-100));

        var removed = _db.Journal.PurgeUndoneOlderThan(now.AddDays(-10).ToUnixTimeSeconds());

        Assert.Equal(0, removed);
        Assert.Single(_db.Journal.LoadActive());
    }

    [Fact]
    public void PurgeUndoneOlderThan_KeepsRecentUndoneRows()
    {
        var now = DateTimeOffset.UtcNow;
        _db.Journal.Append(null, "rename", "recent-undo.src", "recent-undo.dst", now.AddHours(-1));

        foreach (var entry in _db.Journal.LoadActive())
        {
            _db.Journal.MarkUndone(entry.Id);
        }

        var removed = _db.Journal.PurgeUndoneOlderThan(now.AddDays(-1).ToUnixTimeSeconds());

        Assert.Equal(0, removed);
    }

    public void Dispose() => _db.Dispose();
}