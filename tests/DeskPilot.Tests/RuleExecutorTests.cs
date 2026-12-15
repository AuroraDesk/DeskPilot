using DeskPilot.Core.Security;
using DeskPilot.Rules;
using DeskPilot.Rules.Models;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the executor: dry-run leaves the disk alone, a real run moves or renames the file
/// and writes the journal entry before the change.
/// </summary>
public sealed class RuleExecutorTests : IDisposable
{
    private readonly TestDatabase _db = new();
    private readonly string _root;
    private readonly string _target;
    private readonly RuleExecutor _executor;

    private JobReport? _report;

    public RuleExecutorTests()
    {
        _root = Path.Combine(_db.Directory, "root");
        _target = Path.Combine(_root, "target");
        Directory.CreateDirectory(_target);

        _executor = new RuleExecutor(_db.Journal, new PathGuard(Path.GetTempPath()))
        {
            Roots = [_root]
        };

        _executor.JobCompleted += (_, report) => _report = report;
    }

    [Fact]
    public async Task DryRun_LeavesTheDiskAlone()
    {
        var file = Write("report.txt");

        await RunAsync(new[] { Move(file) }, dryRun: true);

        Assert.True(File.Exists(file));
        Assert.False(File.Exists(Path.Combine(_target, "report.txt")));
        Assert.Equal(OperationResult.Simulated, Single().Result);
        Assert.Equal(0, _db.Journal.Count());
    }

    [Fact]
    public async Task Move_AppliesTheChangeAndWritesTheJournal()
    {
        var file = Write("report.txt");

        await RunAsync(new[] { Move(file) }, dryRun: false);

        Assert.False(File.Exists(file));
        Assert.True(File.Exists(Path.Combine(_target, "report.txt")));

        var entry = Assert.Single(_db.Journal.LoadActive());
        Assert.Equal("move", entry.Op);
        Assert.Equal(file, entry.Src);
        Assert.Equal(Path.Combine(_target, "report.txt"), entry.Dst);
        Assert.False(entry.Undone);
        Assert.Equal(OperationResult.Applied, Single().Result);
    }

    [Fact]
    public async Task Rename_KeepsTheFileInTheSameFolder()
    {
        var file = Write("report.txt");

        var operation = new PlannedOperation
        {
            Rule = new FileRule
            {
                Id = 7,
                Name = "rename",
                Condition = new RuleCondition { Ext = ["txt"] },
                Action = new RuleAction { Type = RuleActionType.Rename, Template = "new-{name}{ext}" }
            },
            Facts = Facts(file),
            SourcePath = file,
            DestinationPath = Path.Combine(_root, "new-report.txt")
        };

        await RunAsync([operation], dryRun: false);

        Assert.False(File.Exists(file));
        Assert.True(File.Exists(Path.Combine(_root, "new-report.txt")));

        var entry = Assert.Single(_db.Journal.LoadActive());
        Assert.Equal("rename", entry.Op);
        Assert.Equal(Path.Combine(_root, "new-report.txt"), entry.Dst);
    }

    [Fact]
    public async Task DestinationAppearsInBetween_IsSkipped()
    {
        var file = Write("report.txt");
        File.WriteAllText(Path.Combine(_target, "report.txt"), "occupied");

        await RunAsync(new[] { Move(file) }, dryRun: false);

        Assert.True(File.Exists(file));
        Assert.Equal(OperationResult.Skipped, Single().Result);
        Assert.Equal("файл назначения уже существует", Single().Message);
        Assert.Equal(0, _db.Journal.Count());
    }

    [Fact]
    public async Task MissingSource_IsSkipped()
    {
        var file = Path.Combine(_root, "gone.txt");

        await RunAsync(new[] { Move(file) }, dryRun: false);

        Assert.Equal(OperationResult.Skipped, Single().Result);
        Assert.Equal("исходный файл исчез", Single().Message);
    }

    [Fact]
    public async Task OutsideWhitelist_IsSkipped()
    {
        var outside = Path.Combine(_db.Directory, "outside");
        Directory.CreateDirectory(outside);
        var file = Path.Combine(outside, "report.txt");
        File.WriteAllText(file, "x");

        await RunAsync(new[] { Move(file) }, dryRun: false);

        Assert.True(File.Exists(file));
        Assert.Equal(OperationResult.Skipped, Single().Result);
        Assert.Equal("вне белого списка", Single().Message);
    }

    [Fact]
    public async Task FailedMove_MarksTheJournalEntryUndone()
    {
        var file = Write("report.txt");

        // The destination folder is a plain file, so the move cannot succeed.
        var blocker = Path.Combine(_target, "blocked");
        File.WriteAllText(blocker, "not a folder");

        var operation = Move(file) with
        {
            DestinationPath = Path.Combine(blocker, "report.txt")
        };

        await RunAsync([operation], dryRun: false);

        Assert.Equal(OperationResult.Failed, Single().Result);

        var entry = Assert.Single(_db.Journal.LoadRecent());
        Assert.True(entry.Undone);
    }

    [Fact]
    public async Task RejectedOperation_IsSkippedWithoutTouchingTheDisk()
    {
        var file = Write("report.txt");

        var operation = Move(file) with { SkipReason = "файл вне разрешённых корней" };

        await RunAsync([operation], dryRun: false);

        Assert.True(File.Exists(file));
        Assert.Equal(OperationResult.Skipped, Single().Result);
    }

    public void Dispose()
    {
        _executor.Dispose();
        _db.Dispose();
    }

    private async Task RunAsync(IReadOnlyList<PlannedOperation> operations, bool dryRun)
    {
        _executor.Enqueue(new RuleJob(operations, dryRun) { Source = "test" });
        await _executor.DrainAsync(TimeSpan.FromSeconds(10));
    }

    private OperationReport Single()
    {
        Assert.NotNull(_report);
        var report = Assert.Single(_report!.Reports);
        return report;
    }

    private PlannedOperation Move(string source) => new()
    {
        Rule = new FileRule
        {
            Id = 7,
            Name = "move",
            Condition = new RuleCondition { Ext = ["txt"] },
            Action = new RuleAction { Type = RuleActionType.Move, Target = _target }
        },
        Facts = Facts(source),
        SourcePath = source,
        DestinationPath = Path.Combine(_target, Path.GetFileName(source))
    };

    private static FileFacts Facts(string path)
    {
        var name = Path.GetFileName(path);

        return new FileFacts
        {
            Path = path,
            Name = name,
            Ext = Path.GetExtension(name).ToLowerInvariant(),
            SizeBytes = 0,
            ModifiedUtc = DateTimeOffset.UtcNow
        };
    }

    private string Write(string relativePath)
    {
        var full = Path.Combine(_root, relativePath);
        Directory.CreateDirectory(Path.GetDirectoryName(full)!);
        File.WriteAllText(full, "content");
        return full;
    }
}
