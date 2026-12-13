using Microsoft.Data.Sqlite;

namespace DeskPilot.Data;

/// <summary>
/// Owns the SQLite connection string. Every operation opens a short-lived connection,
/// which keeps the file lock window small and avoids sharing issues.
/// </summary>
public sealed class Database
{
    public const string FileName = "deskpilot.db";

    public Database(string databasePath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(databasePath);
        DatabasePath = databasePath;

        var builder = new SqliteConnectionStringBuilder
        {
            DataSource = databasePath,
            Mode = SqliteOpenMode.ReadWriteCreate,
            Cache = SqliteCacheMode.Shared
        };

        ConnectionString = builder.ToString();
    }

    public string DatabasePath { get; }

    public string ConnectionString { get; }

    /// <summary>Opens and returns a ready-to-use connection.</summary>
    public SqliteConnection Open()
    {
        var directory = Path.GetDirectoryName(DatabasePath);
        if (!string.IsNullOrEmpty(directory))
        {
            Directory.CreateDirectory(directory);
        }

        var connection = new SqliteConnection(ConnectionString);
        connection.Open();
        return connection;
    }
}
