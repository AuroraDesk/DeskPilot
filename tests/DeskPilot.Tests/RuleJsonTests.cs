using DeskPilot.Rules;
using DeskPilot.Rules.Models;

namespace DeskPilot.Tests;

/// <summary>Round-trip and validation tests for the rule JSON format.</summary>
public sealed class RuleJsonTests
{
    [Fact]
    public void Condition_RoundTrips()
    {
        var condition = new RuleCondition
        {
            Ext = [".txt", ".md"],
            NameRegex = "^report",
            SizeBytes = new SizeCondition { Gt = 10, Lt = 1000 },
            ModifiedDays = new ModifiedDaysCondition { Gt = 30 },
            PathUnder = [@"C:\Work"]
        };

        var parsed = RuleJson.TryParseCondition(
            RuleJson.SerializeCondition(condition),
            out var result,
            out var error);

        Assert.True(parsed, error);
        Assert.Equal([".txt", ".md"], result.Ext);
        Assert.Equal("^report", result.NameRegex);
        Assert.Equal(10, result.SizeBytes?.Gt);
        Assert.Equal(1000, result.SizeBytes?.Lt);
        Assert.Equal(30, result.ModifiedDays?.Gt);
        Assert.Equal([@"C:\Work"], result.PathUnder);
    }

    [Fact]
    public void Condition_EmptyJson_YieldsEmptyCondition()
    {
        var ok = RuleJson.TryParseCondition(null, out var condition, out var error);

        Assert.True(ok, error);
        Assert.True(condition.IsEmpty);
    }

    [Fact]
    public void Condition_BrokenJson_IsRejected()
    {
        var ok = RuleJson.TryParseCondition("{ not json", out _, out var error);

        Assert.False(ok);
        Assert.Contains("Некорректный JSON", error);
    }

    [Fact]
    public void Action_MoveWithoutTarget_IsRejected()
    {
        var ok = RuleJson.TryParseAction(
            """{"type":"move"}""",
            out _,
            out var error);

        Assert.False(ok);
        Assert.Contains("целевая папка", error);
    }

    [Fact]
    public void Action_UnknownType_IsRejected()
    {
        var ok = RuleJson.TryParseAction(
            """{"type":"delete","target":"C:\\x"}""",
            out _,
            out var error);

        Assert.False(ok);
        Assert.Contains("delete", error);
    }

    [Fact]
    public void Action_Rename_RoundTrips()
    {
        var action = new RuleAction { Type = RuleActionType.Rename, Template = "{date}-{name}{ext}" };

        var ok = RuleJson.TryParseAction(RuleJson.SerializeAction(action), out var parsed, out var error);

        Assert.True(ok, error);
        Assert.Equal(RuleActionType.Rename, parsed.Type);
        Assert.Equal("{date}-{name}{ext}", parsed.Template);
    }

    [Fact]
    public void Action_Missing_IsRejected()
    {
        var ok = RuleJson.TryParseAction(null, out _, out var error);

        Assert.False(ok);
        Assert.Contains("нет действия", error);
    }

    [Fact]
    public void Rule_RoundTripsThroughExportList()
    {
        var rules = new[]
        {
            new FileRule
            {
                Id = 1,
                Name = "Архив",
                Condition = new RuleCondition { Ext = [".zip"], ModifiedDays = new ModifiedDaysCondition { Gt = 30 } },
                Action = new RuleAction { Type = RuleActionType.Move, Target = @"C:\Archive" },
                CreatedUtc = new DateTimeOffset(2026, 1, 2, 3, 4, 5, TimeSpan.Zero)
            },
            new FileRule
            {
                Id = 2,
                Name = "Имя по дате",
                Condition = new RuleCondition { Ext = [".pdf"] },
                Action = new RuleAction { Type = RuleActionType.Rename, Template = "{date}-{name}{ext}" },
                CreatedUtc = new DateTimeOffset(2026, 1, 3, 3, 4, 5, TimeSpan.Zero)
            }
        };

        var ok = RuleJson.TryParseList(RuleJson.SerializeList(rules), out var parsed, out var error);

        Assert.True(ok, error);
        Assert.NotNull(parsed);
        Assert.Equal(2, parsed!.Count);
        Assert.Equal("Архив", parsed[0].Name);
        Assert.Equal(RuleActionType.Move, parsed[0].Action.Type);
        Assert.Equal(@"C:\Archive", parsed[0].Action.Target);
        Assert.Equal(RuleActionType.Rename, parsed[1].Action.Type);
        Assert.Equal(rules[1].CreatedUtc, parsed[1].CreatedUtc);
    }

    [Fact]
    public void Rule_MissingName_IsRejected()
    {
        var ok = RuleJson.TryParseRule("""{"action":{"type":"rename"}}""", out _, out var error);

        Assert.False(ok);
        Assert.Contains("нет имени", error);
    }

    [Fact]
    public void RuleList_BrokenJson_IsRejected()
    {
        var ok = RuleJson.TryParseList("not json", out _, out var error);

        Assert.False(ok);
        Assert.Contains("Некорректный JSON", error);
    }
}
