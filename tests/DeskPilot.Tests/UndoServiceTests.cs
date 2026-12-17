using DeskPilot.Core.Security;
using DeskPilot.Data.Repositories;
using DeskPilot.Rules;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the journal rollback: move and rename go back, the original place is never
/// overwritten, entries unwind newest first and a refused rollback stays active.
/// </summary>
public sealed class UndoServiceTests : IDisposable
{
    private readonly TestDatabase _db = new();
    private readonly string _root;
    private readonly string _target;
    private readonly UndoService _service;
    private readonly IReadOnlyList<string> _roots;

    public UndoServiceTests()
    {
        _root = Path.Combine(_db.Directory, "root");
        _target = Path.Combine(_root, "target");
        Directory.CreateDirectory(_target);

        _service = new UndoService(_db.Journal, new PathGuard(Path.GetTempPath()));
        _roots = [_root];
    }

    [Fact]
    public void UndoLast_Move_PutsFileBackAndMarksUndone()
    {
        var src = Write("report.txt");
        var dst = Path.Combine(_target, "report.txt");
        MoveFile(src, dst);
        var id = Record("move", src, dst);

        var report = _service.UndoLast(_roots);

        Assert.Equal(UndoResult.Undone, Assert.Single(report.Entries).Result);
        Assert.True(File.Exists(src));
        Assert.False(File.Exists(dst));
        Assert.Empty(_db.Journal.LoadActive());
        Assert.True(_db.Journal.LoadRecent().Single(e => e.Id == id).Undone);
    }

    [Fact]
    public void UndoLast_Rename_PutsNameBack()
    {
        var src = Write("report.txt");
        var dst = Path.Combine(_root, "new-report.txt");
        MoveFile(src, dst);
        Record("rename", src, dst);

        var report = _service.UndoLast(_roots);

        Assert.Equal(UndoResult.Undone, Assert.Single(report.Entries).Result);
        Assert.True(File.Exists(src));
        Assert.False(File.Exists(dst));
    }

    [Fact]
    public void Rename_OriginalPlaceTaken_IsSkippedAndStaysActive()
    {
        var src = Write("report.txt");
        var dst = Path.Combine(_root, "new-report.txt");
        MoveFile(src, dst);
        Record("rename", src, dst);

        // Someone created a new file with the old name in the meantime.
        File.WriteAllText(src, "fresh file");

        var report = _service.UndoLast(_roots);

        var line = Assert.Single(report.Entries);
        Assert.Equal(UndoResult.Skipped, line.Result);
        Assert.Equal("исходное место занято", line.Message);
        Assert.True(File.Exists(dst));
        Assert.Equal("fresh file", File.ReadAllText(src));
        Assert.Single(_db.Journal.LoadActive());
    }

    [Fact]
    public void Move_OriginalPlaceTaken_IsSkipped()
    {
        var src = Write("report.txt");
        var dst = Path.Combine(_target, "report.txt");
        MoveFile(src, dst);
        Record("move", src, dst);

        File.WriteAllText(src, "another file");

        var report = _service.UndoLast(_roots);

        Assert.Equal(UndoResult.Skipped, Assert.Single(report.Entries).Result);
        Assert.True(File.Exists(dst));
        Assert.Single(_db.Journal.LoadActive());
    }

    [Fact]
    public void DestinationMissing_IsSkipped()
    {
        var src = Write("report.txt");
        var dst = Path.Combine(_target, "report.txt");
        MoveFile(src, dst);
        Record("move", src, dst);

        // The user moved or deleted the file by hand after the operation.
        File.Delete(dst);

        var report = _service.UndoLast(_roots);

        var line = Assert.Single(report.Entries);
        Assert.Equal(UndoResult.Skipped, line.Result);
        Assert.Equal("файл не найден на новом месте", line.Message);
        Assert.Single(_db.Journal.LoadActive());
    }

    [Fact]
    public void UndoSelected_UnwindsNewestFirst()
    {
        // A chain: report.txt -> report(1).txt -> report(2).txt. Undoing in any other order
        // would fail, because the intermediate name is still taken.
        var a = Write("report.txt");
        var b = Path.Combine(_root, "report(1).txt");
        var c = Path.Combine(_root, "report(2).txt");

        MoveFile(a, b);
        Record("rename", a, b);
        MoveFile(b, c);
        Record("rename", b, c);

        var entries = _db.Journal.LoadActive();
        var report = _service.UndoSelected(entries, _roots);

        Assert.Equal(2, report.UndoneCount);
        Assert.Equal(0, report.SkippedCount);
        Assert.True(File.Exists(a));
        Assert.False(File.Exists(b));
        Assert.False(File.Exists(c));
        Assert.Empty(_db.Journal.LoadActive());
    }

    [Fact]
    public void UndoSelected_OnlyTouchesChosenEntries()
    {
        var firstSrc = Write("first.txt");
        var firstDst = Path.Combine(_target, "first.txt");
        MoveFile(firstSrc, firstDst);
        Record("move", firstSrc, firstDst);

        var secondSrc = Write("second.txt");
        var secondDst = Path.Combine(_target, "second.txt");
        MoveFile(secondSrc, secondDst);
        Record("move", secondSrc, secondDst);

        // Pick only the older entry, as the journal screen does with a period filter.
        var chosen = _db.Journal.LoadActive().Where(e => e.Src == firstSrc).ToList();
        var report = _service.UndoSelected(chosen, _roots);

        Assert.Equal(UndoResult.Undone, Assert.Single(report.Entries).Result);
        Assert.True(File.Exists(firstSrc));
        Assert.True(File.Exists(secondDst));
        Assert.False(File.Exists(secondSrc));
        Assert.Single(_db.Journal.LoadActive());
    }

    [Fact]
    public void OutsideWhitelist_IsSkipped()
    {
        var src = Write("report.txt");
        var dst = Path.Combine(_target, "report.txt");
        MoveFile(src, dst);
        Record("move", src, dst);

        var report = _service.UndoSelected(_db.Journal.LoadActive(), [Path.Combine(_db.Directory, "other")]);

        var line = Assert.Single(report.Entries);
        Assert.Equal(UndoResult.Skipped, line.Result);
        Assert.Equal("путь вне белого списка", line.Message);
        Assert.True(File.Exists(dst));
        Assert.Single(_db.Journal.LoadActive());
    }

    [Fact]
    public void AlreadyUndone_IsSkipped()
    {
        var src = Write("report.txt");
        var dst = Path.Combine(_target, "report.txt");
        MoveFile(src, dst);
        var id = Record("move", src, dst);
        _db.Journal.MarkUndone(id);

        var report = _service.UndoSelected(_db.Journal.LoadRecent(), _roots);

        var line = Assert.Single(report.Entries);
        Assert.Equal(UndoResult.Skipped, line.Result);
        Assert.Equal("уже отменено", line.Message);
    }

    [Fact]
    public void FailedRollback_StaysActive()
    {
        var src = Path.Combine(_root, "missing-folder", "report.txt");
        var dst = Path.Combine(_target, "report.txt");
        File.WriteAllText(dst, "content");
        Record("move", src, dst);

        var report = _service.UndoLast(_roots);

        var line = Assert.Single(report.Entries);
        Assert.Equal(UndoResult.Failed, line.Result);
        Assert.False(string.IsNullOrWhiteSpace(line.Message));
        Assert.True(File.Exists(dst));
        Assert.Single(_db.Journal.LoadActive());
    }

    [Fact]
    public void UnknownOperation_IsSkipped()
    {
        Record("delete", @"C:\root\a.txt", @"C:\root\b.txt");

        var report = _service.UndoLast(_roots);

        var line = Assert.Single(report.Entries);
        Assert.Equal(UndoResult.Skipped, line.Result);
        Assert.Contains("неизвестная операция", line.Message);
    }

    [Fact]
    public void UndoLast_NoEntries_ReturnsEmptyReport()
    {
        var report = _service.UndoLast(_roots);

        Assert.Empty(report.Entries);
        Assert.Equal(0, report.UndoneCount);
    }

    public void Dispose() => _db.Dispose();

    private long Record(string op, string src, string dst)
        => _db.Journal.Append(null, op, src, dst, DateTimeOffset.UtcNow);

    private string Write(string relativePath)
    {
        var full = Path.Combine(_root, relativePath);
        Directory.CreateDirectory(Path.GetDirectoryName(full)!);
        File.WriteAllText(full, "content");
        return full;
    }

    private static void MoveFile(string src, string dst) => File.Move(src, dst);
}
