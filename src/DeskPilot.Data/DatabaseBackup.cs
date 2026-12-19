using System.Globalization;
using System.IO;
using Microsoft.Data.Sqlite;

namespace DeskPilot.Data;

/// <summary>
/// Creates a consistent snapshot of the SQLite database with <c>VACUUM INTO</c>. VACUUM reads
/// the live WAL and writes a standalone <c>.db</c> file, so the backup is crash-consistent even
/// while the app is running. Old backups are rotated: only the newest <see cref="KeepCount"/>
/// are kept. Failures are swallowed on purpose — a backup must never break the app.
/// </summary>
public sealed class DatabaseBackup
{
    /// <summary>Number of completed backups to keep before the oldest one is removed.</summary>
    public const int DefaultKeepCount = 5;

    private const string BackupFolder = "backups";
    private const string FilePrefix = "deskpilot-";

    private readonly Database _database;
    private readonly string _folder;
    private readonly int _keepCount;

    public DatabaseBackup(Database database, int keepCount = DefaultKeepCount)
    {
        ArgumentNullException.ThrowIfNull(database);
        _database = database;

        var directory = Path.GetDirectoryName(database.DatabasePath);
        _folder = Path.Combine(string.IsNullOrEmpty(directory) ? "." : directory, BackupFolder);
        _keepCount = Math.Max(1, keepCount);
    }

    /// <summary>Full path of the backups folder.</summary>
    public string Folder => _folder;

    /// <summary>
    /// Writes a snapshot into the backups folder and trims old ones. Returns the new snapshot
    /// path, or null when the backup could not be taken.
    /// </summary>
    public string? BackupNow()
    {
        try
        {
            Directory.CreateDirectory(_folder);

            var stamp = DateTimeOffset.Now.ToString("yyyyMMdd-HHmmss", CultureInfo.InvariantCulture);
            var target = Path.Combine(_folder, FilePrefix + stamp + ".db");

            using (var connection = _database.Open())
            using (var command = connection.CreateCommand())
            {
                command.CommandText = "VACUUM INTO $path";
                command.Parameters.AddWithValue("$path", target);
                command.ExecuteNonQuery();
            }

            Rotate();
            return target;
        }
        catch (Exception ex) when (ex is SqliteException or IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    private void Rotate()
    {
        var files = Directory.GetFiles(_folder, FilePrefix + "*.db")
            .OrderByDescending(file => file, StringComparer.Ordinal)
            .ToList();

        foreach (var stale in files.Skip(_keepCount))
        {
            try
            {
                File.Delete(stale);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // Best effort: a locked old backup is simply left alone.
            }
        }
    }
}