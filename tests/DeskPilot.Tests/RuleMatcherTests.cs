using DeskPilot.Rules;
using DeskPilot.Rules.Models;

namespace DeskPilot.Tests;

/// <summary>Unit tests for the rule matcher: every condition branch, alone and combined.</summary>
public sealed class RuleMatcherTests
{
    private static readonly DateTimeOffset Now = new(2026, 12, 14, 12, 0, 0, TimeSpan.Zero);

    [Fact]
    public void EmptyCondition_MatchesNothing()
    {
        var rule = Rule(new RuleCondition(), new RuleAction { Type = RuleActionType.Rename });

        Assert.False(RuleMatcher.Matches(rule, Facts("report.txt"), Now));
    }

    [Theory]
    [InlineData("txt")]
    [InlineData(".TXT")]
    [InlineData(" .txt ")]
    public void Ext_MatchesCaseInsensitivelyAndWithOptionalDot(string configured)
    {
        var rule = Rule(new RuleCondition { Ext = [configured] }, new RuleAction { Type = RuleActionType.Rename });

        Assert.True(RuleMatcher.Matches(rule, Facts("report.txt"), Now));
    }

    [Fact]
    public void Ext_OtherExtension_DoesNotMatch()
    {
        var rule = Rule(new RuleCondition { Ext = ["txt"] }, new RuleAction { Type = RuleActionType.Rename });

        Assert.False(RuleMatcher.Matches(rule, Facts("report.docx"), Now));
    }

    [Fact]
    public void NameRegex_MatchesName()
    {
        var rule = Rule(
            new RuleCondition { NameRegex = @"^invoice-\d{4}" },
            new RuleAction { Type = RuleActionType.Rename });

        Assert.True(RuleMatcher.Matches(rule, Facts("invoice-2026.pdf"), Now));
        Assert.False(RuleMatcher.Matches(rule, Facts("report-invoice.pdf"), Now));
    }

    [Fact]
    public void NameRegex_BrokenPattern_DoesNotThrow()
    {
        var rule = Rule(
            new RuleCondition { NameRegex = "[" },
            new RuleAction { Type = RuleActionType.Rename });

        Assert.False(RuleMatcher.Matches(rule, Facts("report.txt"), Now));
    }

    [Theory]
    [InlineData(101, true)]
    [InlineData(100, false)]
    public void SizeBytes_GreaterThan_IsStrict(long size, bool expectMatch)
    {
        var rule = Rule(
            new RuleCondition { SizeBytes = new SizeCondition { Gt = 100 } },
            new RuleAction { Type = RuleActionType.Rename });

        Assert.Equal(expectMatch, RuleMatcher.Matches(rule, Facts("report.txt", size: size), Now));
    }

    [Theory]
    [InlineData(99, true)]
    [InlineData(100, false)]
    public void SizeBytes_LessThan_IsStrict(long size, bool expectMatch)
    {
        var rule = Rule(
            new RuleCondition { SizeBytes = new SizeCondition { Lt = 100 } },
            new RuleAction { Type = RuleActionType.Rename });

        Assert.Equal(expectMatch, RuleMatcher.Matches(rule, Facts("report.txt", size: size), Now));
    }

    [Fact]
    public void ModifiedDays_OlderThan_Greater()
    {
        var rule = Rule(
            new RuleCondition { ModifiedDays = new ModifiedDaysCondition { Gt = 30 } },
            new RuleAction { Type = RuleActionType.Rename });

        var old = Facts("report.txt", modifiedUtc: Now.AddDays(-45));
        var fresh = Facts("report.txt", modifiedUtc: Now.AddDays(-1));

        Assert.True(RuleMatcher.Matches(rule, old, Now));
        Assert.False(RuleMatcher.Matches(rule, fresh, Now));
    }

    [Fact]
    public void PathUnder_MatchesDirectoryBoundary()
    {
        var rule = Rule(
            new RuleCondition { PathUnder = [@"C:\Work"] },
            new RuleAction { Type = RuleActionType.Rename });

        Assert.True(RuleMatcher.Matches(rule, Facts(@"C:\Work\a\b\report.txt"), Now));
        Assert.False(RuleMatcher.Matches(rule, Facts(@"C:\Working\report.txt"), Now));
    }

    [Fact]
    public void AllConditions_MustHoldTogether()
    {
        var condition = new RuleCondition
        {
            Ext = ["txt"],
            NameRegex = "^report",
            SizeBytes = new SizeCondition { Gt = 10 },
            ModifiedDays = new ModifiedDaysCondition { Lt = 7 }
        };

        var rule = Rule(condition, new RuleAction { Type = RuleActionType.Rename });

        var good = Facts(
            @"C:\Work\report.txt",
            size: 100,
            modifiedUtc: Now.AddDays(-2));

        Assert.True(RuleMatcher.Matches(rule, good, Now));

        // Same file, wrong extension: every other condition still holds.
        Assert.False(RuleMatcher.Matches(rule, Facts(@"C:\Work\report.docx", size: 100, modifiedUtc: Now.AddDays(-2)), Now));
    }

    [Theory]
    [InlineData("report.txt", "rep", true)]
    [InlineData("report.txt", "fin", false)]
    [InlineData("Report.pdf", "REP", true)]
    public void NameStartsWith_MatchesCaseInsensitively(string file, string prefix, bool expectMatch)
    {
        var rule = Rule(
            new RuleCondition { NameStartsWith = prefix },
            new RuleAction { Type = RuleActionType.Rename });

        Assert.Equal(expectMatch, RuleMatcher.Matches(rule, Facts("C:\\Work\\" + file), Now));
    }

    [Theory]
    [InlineData("report.txt", ".txt", true)]
    [InlineData("report.docx", ".txt", false)]
    [InlineData("report.TXT", "txt", true)]
    public void NameEndsWith_MatchesCaseInsensitively(string file, string suffix, bool expectMatch)
    {
        var rule = Rule(
            new RuleCondition { NameEndsWith = suffix },
            new RuleAction { Type = RuleActionType.Rename });

        Assert.Equal(expectMatch, RuleMatcher.Matches(rule, Facts("C:\\Work\\" + file), Now));
    }

    private static FileRule Rule(RuleCondition condition, RuleAction action) => new()
    {
        Name = "test",
        Condition = condition,
        Action = action
    };

    private static FileFacts Facts(
        string path,
        long size = 1,
        DateTimeOffset? modifiedUtc = null)
    {
        var name = Path.GetFileName(path);

        return new FileFacts
        {
            Path = path,
            Name = name,
            Ext = Path.GetExtension(name).ToLowerInvariant(),
            SizeBytes = size,
            ModifiedUtc = modifiedUtc ?? Now.AddDays(-1)
        };
    }
}
