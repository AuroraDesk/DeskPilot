using DeskPilot.Data;
using DeskPilot.Data.Repositories;

namespace DeskPilot.Tests;

/// <summary>
/// A throw-away SQLite database in a temporary folder, migrated and ready to use. Disposed
/// with the test; the folder is removed afterwards.
/// </summary>
internal sealed class TestDatabase : IDisposable
{
    public TestDatabase()
    {
        Directory = Path.Combine(Path.GetTempPath(), "deskpilot-tests", Guid.NewGuid().ToString("N"));
        System.IO.Directory.CreateDirectory(Directory);

        Database = new Database(Path.Combine(Directory, "test.db"));
        new DatabaseMigrator().Migrate(Database);

        Items = new ItemsRepository(Database);
        Roots = new RootsRepository(Database);
        Settings = new SettingsRepository(Database);
        Rules = new RulesRepository(Database);
        Journal = new JournalRepository(Database);
    }

    public string Directory { get; }

    public Database Database { get; }

    public ItemsRepository Items { get; }

    public RootsRepository Roots { get; }

    public SettingsRepository Settings { get; }

    public RulesRepository Rules { get; }

    public JournalRepository Journal { get; }

    public void Dispose()
    {
        // The connections are short-lived, so a plain delete is enough. Failures are ignored:
        // a leftover temp folder must never fail a test.
        try
        {
            System.IO.Directory.Delete(Directory, recursive: true);
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }
}
