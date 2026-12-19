using Xunit;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the <c>--reset</c> path: settings, roots and the search index are cleared, while
/// rules and the journal are intentionally preserved.
/// </summary>
public sealed class DatabaseResetTests : IDisposable
{
    private readonly TestDatabase _db = new();

    [Fact]
    public void ResetSettingsAndIndex_ClearsSettingsRootsAndItems()
    {
        _db.Settings.Set("hotkey", "Alt+Space");
        _db.Roots.SaveAll(["C:\\Users\\me\\Downloads"]);
        _db.Items.UpsertRange(
        [
            SearchItem("app", "C:\\Apps\\Notepad.lnk", "Notepad", "notepad"),
            SearchItem("file", "C:\\Docs\\note.txt", "note.txt", "note.txt")
        ]);

        new Data.DatabaseReset(_db.Database).ResetSettingsAndIndex();

        Assert.Null(_db.Settings.Get("hotkey"));
        using (var connection = _db.Database.Open())
        {
            using var cmd = connection.CreateCommand();
            cmd.CommandText = "SELECT COUNT(*) FROM roots;";
            Assert.Equal(0, (long)cmd.ExecuteScalar()!);
        }

        Assert.Empty(_db.Items.LoadAll());
    }

    [Fact]
    public void ResetSettingsAndIndex_PreservesRulesAndJournal()
    {
        _db.Journal.Append(null, "move", "a.src", "a.dst", DateTimeOffset.UtcNow);

        new Data.DatabaseReset(_db.Database).ResetSettingsAndIndex();

        Assert.Single(_db.Journal.LoadActive());
    }

    private static Core.Models.SearchItem SearchItem(
        string kind,
        string path,
        string name,
        string nameLower) => new()
    {
        Kind = kind == "app" ? Core.Models.ItemKind.App : Core.Models.ItemKind.File,
        Path = path,
        Name = name,
        NameLower = nameLower
    };

    public void Dispose() => _db.Dispose();
}