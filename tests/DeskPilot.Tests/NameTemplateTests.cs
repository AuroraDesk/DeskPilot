using DeskPilot.Rules;
using DeskPilot.Rules.Models;

namespace DeskPilot.Tests;

/// <summary>Unit tests for the name template and the conflict resolver.</summary>
public sealed class NameTemplateTests
{
    private static readonly DateTimeOffset Now = new(2026, 12, 14, 12, 0, 0, TimeSpan.Zero);

    [Fact]
    public void EmptyTemplate_KeepsOriginalName()
    {
        var name = NameTemplate.Build(new RuleAction { Type = RuleActionType.Rename }, Facts("report.txt"), Now);

        Assert.Equal("report.txt", name);
    }

    [Fact]
    public void AllTokens_AreReplaced()
    {
        var action = new RuleAction { Type = RuleActionType.Rename, Template = "{date}-{name}{ext}" };

        var name = NameTemplate.Build(action, Facts("report.txt"), Now);

        Assert.Equal($"{Now.ToLocalTime():yyyy-MM-dd}-report.txt", name);
    }

    [Fact]
    public void Tokens_AreCaseInsensitive()
    {
        var action = new RuleAction { Type = RuleActionType.Rename, Template = "{NAME}_{EXT}" };

        var name = NameTemplate.Build(action, Facts("report.txt"), Now);

        Assert.Equal("report_.txt", name);
    }

    [Fact]
    public void InvalidFileName_ReturnsNull()
    {
        var action = new RuleAction { Type = RuleActionType.Rename, Template = "a:b" };

        Assert.Null(NameTemplate.Build(action, Facts("report.txt"), Now));
    }

    [Fact]
    public void ResolveConflict_ReturnsFirstFreeName()
    {
        var taken = new HashSet<string>(StringComparer.Ordinal) { "report.txt", "report(1).txt" };

        var name = NameTemplate.ResolveConflict("report.txt", candidate => taken.Contains(candidate));

        Assert.Equal("report(2).txt", name);
    }

    [Fact]
    public void ResolveConflict_FreeName_StaysUnchanged()
    {
        var name = NameTemplate.ResolveConflict("report.txt", _ => false);

        Assert.Equal("report.txt", name);
    }

    [Fact]
    public void ResolveConflict_NameWithoutExtension_SuffixGoesLast()
    {
        var taken = new HashSet<string>(StringComparer.Ordinal) { "notes", "notes(1)" };

        var name = NameTemplate.ResolveConflict("notes", candidate => taken.Contains(candidate));

        Assert.Equal("notes(2)", name);
    }

    private static FileFacts Facts(string name) => new()
    {
        Path = Path.Combine(@"C:\Work", name),
        Name = name,
        Ext = Path.GetExtension(name).ToLowerInvariant(),
        SizeBytes = 10,
        ModifiedUtc = Now.AddDays(-1)
    };
}
