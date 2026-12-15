using DeskPilot.Rules;
using DeskPilot.Rules.Models;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the rule store on top of the real database: rules survive a round-trip through the
/// JSON columns, and a broken row is reported instead of breaking the whole list.
/// </summary>
public sealed class RuleStoreTests
{
    [Fact]
    public void Add_LoadAll_RoundTrips()
    {
        using var db = new TestDatabase();
        var store = new RuleStore(db.Rules);

        var id = store.Add(new FileRule
        {
            Name = "Архив",
            Condition = new RuleCondition { Ext = [".zip"] },
            Action = new RuleAction { Type = RuleActionType.Move, Target = @"C:\Archive" }
        });

        Assert.True(id > 0);
        Assert.Equal(1, store.Count());

        var rules = store.LoadAll(out var broken);
        Assert.Empty(broken);

        var rule = Assert.Single(rules);
        Assert.Equal(id, rule.Id);
        Assert.Equal("Архив", rule.Name);
        Assert.True(rule.Enabled);
        Assert.Equal([".zip"], rule.Condition.Ext);
        Assert.Equal(RuleActionType.Move, rule.Action.Type);
        Assert.Equal(@"C:\Archive", rule.Action.Target);
    }

    [Fact]
    public void Save_UpdatesTheExistingRow()
    {
        using var db = new TestDatabase();
        var store = new RuleStore(db.Rules);

        var id = store.Add(new FileRule
        {
            Name = "before",
            Condition = new RuleCondition { Ext = [".txt"] },
            Action = new RuleAction { Type = RuleActionType.Rename }
        });

        store.Save(new FileRule
        {
            Id = id,
            Name = "after",
            Condition = new RuleCondition { Ext = [".md"] },
            Action = new RuleAction { Type = RuleActionType.Rename, Template = "{date}-{name}{ext}" }
        });

        Assert.Equal(1, store.Count());

        var rule = Assert.Single(store.LoadAll(out _));
        Assert.Equal("after", rule.Name);
        Assert.Equal([".md"], rule.Condition.Ext);
        Assert.Equal("{date}-{name}{ext}", rule.Action.Template);
    }

    [Fact]
    public void SetEnabled_FlipsTheFlag()
    {
        using var db = new TestDatabase();
        var store = new RuleStore(db.Rules);

        var id = store.Add(new FileRule
        {
            Name = "flag",
            Condition = new RuleCondition { Ext = [".txt"] },
            Action = new RuleAction { Type = RuleActionType.Rename }
        });

        store.SetEnabled(id, false);
        Assert.False(Assert.Single(store.LoadAll(out _)).Enabled);

        store.SetEnabled(id, true);
        Assert.True(Assert.Single(store.LoadAll(out _)).Enabled);
    }

    [Fact]
    public void Delete_RemovesTheRule()
    {
        using var db = new TestDatabase();
        var store = new RuleStore(db.Rules);

        var id = store.Add(new FileRule
        {
            Name = "gone",
            Condition = new RuleCondition { Ext = [".txt"] },
            Action = new RuleAction { Type = RuleActionType.Rename }
        });

        store.Delete(id);

        Assert.Empty(store.LoadAll(out _));
        Assert.Equal(0, store.Count());
    }

    [Fact]
    public void LoadAll_BrokenRow_IsReportedAndSkipped()
    {
        using var db = new TestDatabase();
        var store = new RuleStore(db.Rules);

        // A row the store cannot parse: an action that is not a move or a rename.
        db.Rules.Insert(
            "broken",
            true,
            "{}",
            """{"type":"delete","target":"C:\\x"}""",
            DateTimeOffset.UtcNow);

        var rules = store.LoadAll(out var broken);

        Assert.Empty(rules);
        var problem = Assert.Single(broken);
        Assert.Contains("broken", problem);
    }

    [Fact]
    public void Journal_AppendAndMarkUndone()
    {
        using var db = new TestDatabase();

        var id = db.Journal.Append(1, "move", @"C:\a.txt", @"C:\b\a.txt", DateTimeOffset.UtcNow);
        Assert.True(id > 0);

        var entry = Assert.Single(db.Journal.LoadActive());
        Assert.Equal(1, entry.RuleId);
        Assert.Equal("move", entry.Op);
        Assert.False(entry.Undone);

        db.Journal.MarkUndone(id);

        Assert.Empty(db.Journal.LoadActive());
        Assert.Equal(1, db.Journal.Count(undone: true));
    }

    [Fact]
    public void Journal_LoadRecent_FiltersByTimeAndLimit()
    {
        using var db = new TestDatabase();
        var now = DateTimeOffset.UtcNow;

        db.Journal.Append(null, "move", @"C:\old.txt", null, now.AddDays(-10));
        db.Journal.Append(null, "rename", @"C:\new.txt", null, now);

        var recent = db.Journal.LoadRecent(fromUnixSeconds: now.AddDays(-1).ToUnixTimeSeconds());
        Assert.Single(recent);
        Assert.Equal(@"C:\new.txt", recent[0].Src);

        var limited = db.Journal.LoadRecent(limit: 1);
        Assert.Single(limited);
        Assert.Equal(@"C:\new.txt", limited[0].Src);
    }
}
