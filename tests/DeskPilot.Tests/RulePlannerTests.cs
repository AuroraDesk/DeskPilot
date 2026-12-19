using DeskPilot.Core.Security;
using DeskPilot.Rules;
using DeskPilot.Rules.Models;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the planner: the whitelist is enforced on both ends, a no-op rename is refused and
/// a taken destination gets a numeric suffix.
/// </summary>
public sealed class RulePlannerTests : IDisposable
{
    private readonly string _root;
    private readonly string _target;
    private readonly RulePlanner _planner;
    private readonly IReadOnlyList<string> _roots;

    public RulePlannerTests()
    {
        _root = Path.Combine(Path.GetTempPath(), "deskpilot-planner", Guid.NewGuid().ToString("N"));
        _target = Path.Combine(_root, "target");
        Directory.CreateDirectory(_target);

        // The guard sees the temp folder as "our own profile", so nothing inside the test
        // sandbox is treated as another user's folder.
        _planner = new RulePlanner(new PathGuard(Path.GetTempPath()));
        _roots = [_root];
    }

    [Fact]
    public void Plan_MoveInsideRoot_Succeeds()
    {
        var file = Write("report.txt");

        var operation = Assert.Single(_planner.Plan(MoveRule(), [Facts(file)], _roots, DateTimeOffset.UtcNow));

        Assert.True(operation.IsExecutable);
        Assert.Equal(Path.Combine(_target, "report.txt"), operation.DestinationPath);
    }

    [Fact]
    public void Plan_FileOutsideRoot_IsRejected()
    {
        var outside = Path.Combine(Path.GetTempPath(), "deskpilot-outside", Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(outside);

        var file = Path.Combine(outside, "report.txt");
        File.WriteAllText(file, "x");

        var operation = Assert.Single(_planner.Plan(MoveRule(), [Facts(file)], _roots, DateTimeOffset.UtcNow));

        Assert.False(operation.IsExecutable);
        Assert.Equal("файл вне разрешённых корней", operation.SkipReason);
    }

    [Fact]
    public void Plan_ForbiddenDestination_IsRejected()
    {
        var rule = MoveRule() with
        {
            Action = MoveRule().Action with { Target = @"C:\Windows\Temp" }
        };

        var operation = Assert.Single(
            _planner.Plan(rule, [Facts(@"C:\Work\report.txt")], [@"C:\Work"], DateTimeOffset.UtcNow));

        Assert.False(operation.IsExecutable);
        Assert.Equal("папка назначения вне разрешённых корней", operation.SkipReason);
    }

    [Fact]
    public void Plan_MoveWithoutTarget_IsRejected()
    {
        var file = Write("report.txt");
        var rule = MoveRule() with { Action = new RuleAction { Type = RuleActionType.Move } };

        var operation = Assert.Single(_planner.Plan(rule, [Facts(file)], _roots, DateTimeOffset.UtcNow));

        Assert.False(operation.IsExecutable);
        Assert.Equal("не задана целевая папка", operation.SkipReason);
    }

    [Fact]
    public void Plan_RenameWithoutChange_IsRejectedAsNoOp()
    {
        var file = Write("report.txt");
        var rule = RenameRule("{name}{ext}");

        var operation = Assert.Single(_planner.Plan(rule, [Facts(file)], _roots, DateTimeOffset.UtcNow));

        Assert.False(operation.IsExecutable);
        Assert.Equal("имя не изменится", operation.SkipReason);
    }

    [Fact]
    public void Plan_RenameWithTemplate_Succeeds()
    {
        var file = Write("report.txt");
        var rule = RenameRule("old-{name}{ext}");

        var operation = Assert.Single(_planner.Plan(rule, [Facts(file)], _roots, DateTimeOffset.UtcNow));

        Assert.True(operation.IsExecutable);
        Assert.Equal(Path.Combine(_root, "old-report.txt"), operation.DestinationPath);
    }

    [Fact]
    public void Plan_TakenDestination_GetsNumericSuffix()
    {
        var file = Write("report.txt");
        File.WriteAllText(Path.Combine(_target, "report.txt"), "already here");

        var operation = Assert.Single(_planner.Plan(MoveRule(), [Facts(file)], _roots, DateTimeOffset.UtcNow));

        Assert.True(operation.IsExecutable);
        Assert.Equal(Path.Combine(_target, "report(1).txt"), operation.DestinationPath);
    }

    [Fact]
    public void Plan_TwoFilesInOneRun_KeepDistinctDestinations()
    {
        var first = Write("a.txt");
        var second = Write("b.txt");

        var operations = _planner.Plan(
            MoveRule(),
            [Facts(first), Facts(second)],
            _roots,
            DateTimeOffset.UtcNow);

        Assert.Equal(2, operations.Count);
        Assert.All(operations, o => Assert.True(o.IsExecutable));
        Assert.Equal(2, operations.Select(o => o.DestinationPath).Distinct(StringComparer.OrdinalIgnoreCase).Count());
    }

    [Fact]
    public void Plan_NonMatchingFile_IsAbsentFromThePlan()
    {
        var file = Write("report.txt");

        var rule = MoveRule() with
        {
            Condition = new RuleCondition { Ext = ["docx"] }
        };

        var operations = _planner.Plan(rule, [Facts(file)], _roots, DateTimeOffset.UtcNow);

        Assert.Empty(operations);
    }

    public void Dispose()
    {
        try
        {
            Directory.Delete(_root, recursive: true);
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }

    private string Write(string relativePath)
    {
        var full = Path.Combine(_root, relativePath);
        Directory.CreateDirectory(Path.GetDirectoryName(full)!);
        File.WriteAllText(full, "content");
        return full;
    }

    [Fact]
    public void Move_WithYearMonthTemplate_OrganisesIntoDateBuckets()
    {
        var file = Write("scan.pdf");
        var rule = new FileRule
        {
            Name = "archive",
            Condition = new RuleCondition { Ext = ["pdf"] },
            Action = new RuleAction
            {
                Type = RuleActionType.Move,
                Target = Path.Combine(_root, "Archive", "{year}", "{month}")
            }
        };

        // The file is old; the bucket must follow the file's own date, not "today".
        var facts = Facts(file) with
        {
            ModifiedUtc = new DateTimeOffset(2023, 5, 9, 10, 0, 0, TimeSpan.Zero)
        };

        var plan = _planner.Plan(rule, [facts], _roots, new DateTimeOffset(2026, 1, 1, 0, 0, 0, TimeSpan.Zero));

        var operation = Assert.Single(plan);
        Assert.True(operation.IsExecutable, operation.SkipReason);
        Assert.EndsWith(
            Path.Combine("Archive", "2023", "05", "scan.pdf"),
            operation.DestinationPath,
            StringComparison.OrdinalIgnoreCase);
    }

    private FileRule MoveRule() => new()
    {
        Name = "move",
        Condition = new RuleCondition { Ext = ["txt"] },
        Action = new RuleAction { Type = RuleActionType.Move, Target = _target }
    };

    private static FileRule RenameRule(string template) => new()
    {
        Name = "rename",
        Condition = new RuleCondition { Ext = ["txt"] },
        Action = new RuleAction { Type = RuleActionType.Rename, Template = template }
    };

    private static FileFacts Facts(string path)
    {
        var name = Path.GetFileName(path);

        return new FileFacts
        {
            Path = path,
            Name = name,
            Ext = Path.GetExtension(name).ToLowerInvariant(),
            SizeBytes = 1,
            ModifiedUtc = DateTimeOffset.UtcNow.AddDays(-1)
        };
    }
}
