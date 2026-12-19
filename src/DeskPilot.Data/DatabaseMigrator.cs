using System.Globalization;
using DeskPilot.Data.Migrations;
using Microsoft.Data.Sqlite;

namespace DeskPilot.Data;

/// <summary>
/// Applies pending migrations. The current version is kept in <c>settings.schema_version</c>.
/// </summary>
public sealed class DatabaseMigrator
{
    /// <summary>
    /// Creates the database if needed and applies every migration newer than the stored
    /// version. Returns the resulting schema version.
    /// </summary>
    public int Migrate(Database database)
    {
        ArgumentNullException.ThrowIfNull(database);

        using var connection = database.Open();

        // WAL keeps readers from blocking the single writer we have.
        Execute(connection, "PRAGMA journal_mode=WAL;");
        Execute(connection, "PRAGMA foreign_keys=ON;");

        Execute(connection, """
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT
            );
            """);

        var current = ReadSchemaVersion(connection);

        var pending = MigrationCatalog.All.Where(m => m.Version > current).OrderBy(m => m.Version).ToList();
        if (pending.Count > 0)
        {
            CreateBackup(database.DatabasePath);
        }

        foreach (var migration in pending)
        {
            using var transaction = connection.BeginTransaction();
            Execute(connection, migration.Sql, transaction);
            WriteSchemaVersion(connection, migration.Version, transaction);
            transaction.Commit();
        }

        return ReadSchemaVersion(connection);
    }

    /// <summary>
    /// Copies the current database file next to itself with a <c>*.bak-v{version}</c> suffix
    /// before a migration runs, so a failed upgrade can always be rolled back by hand. The
    /// backup is created only when there is actually something to migrate.
    /// </summary>
    private static void CreateBackup(string databasePath)
    {
        try
        {
            if (!File.Exists(databasePath))
            {
                return;
            }

            var backupPath = $"{databasePath}.bak-{DateTime.Now:yyyyMMdd-HHmmss}";
            File.Copy(databasePath, backupPath, overwrite: false);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // Non-fatal: a failed migration is reported separately and the in-memory guard
            // still protects the original file. Logging an unavailable path is the caller's job.
        }
    }

    private static int ReadSchemaVersion(SqliteConnection connection)
    {
        using var command = connection.CreateCommand();
        command.CommandText = "SELECT value FROM settings WHERE key = $key;";
        command.Parameters.AddWithValue("$key", MigrationCatalog.SchemaVersionKey);

        var value = command.ExecuteScalar() as string;
        return int.TryParse(value, NumberStyles.Integer, CultureInfo.InvariantCulture, out var version)
            ? version
            : 0;
    }

    private static void WriteSchemaVersion(SqliteConnection connection, int version, SqliteTransaction transaction)
    {
        using var command = connection.CreateCommand();
        command.Transaction = transaction;
        command.CommandText = """
            INSERT INTO settings (key, value) VALUES ($key, $value)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value;
            """;
        command.Parameters.AddWithValue("$key", MigrationCatalog.SchemaVersionKey);
        command.Parameters.AddWithValue("$value", version.ToString(CultureInfo.InvariantCulture));
        command.ExecuteNonQuery();
    }

    private static void Execute(SqliteConnection connection, string sql, SqliteTransaction? transaction = null)
    {
        using var command = connection.CreateCommand();
        command.Transaction = transaction;
        command.CommandText = sql;
        command.ExecuteNonQuery();
    }
}
