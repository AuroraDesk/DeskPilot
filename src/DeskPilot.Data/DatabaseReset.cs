using Dapper;

namespace DeskPilot.Data;

/// <summary>
/// Wipes the user preferences and the search index. The watched folders (roots) are cleared
/// too and re-seeded with the defaults by <c>RootsProvider</c> on the next read. Rules and
/// the change journal are deliberately kept: <c>--reset</c> is documented as "reset settings
/// and the index", not "factory reset".
/// </summary>
public sealed class DatabaseReset
{
    private readonly Database _database;

    public DatabaseReset(Database database)
    {
        ArgumentNullException.ThrowIfNull(database);
        _database = database;
    }

    public void ResetSettingsAndIndex()
    {
        using var connection = _database.Open();
        using var transaction = connection.BeginTransaction();

        connection.Execute("DELETE FROM settings;", transaction: transaction);
        connection.Execute("DELETE FROM roots;", transaction: transaction);
        connection.Execute("DELETE FROM items;", transaction: transaction);

        transaction.Commit();
    }
}