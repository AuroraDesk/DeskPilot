using System.IO;
using DeskPilot.Data;
using Xunit;

namespace DeskPilot.Tests;

/// <summary>
/// Covers the database backup: a snapshot file is produced and old snapshots are rotated so
/// only the newest <c>keepCount</c> remain.
/// </summary>
public sealed class DatabaseBackupTests : IDisposable
{
    private readonly TestDatabase _db = new();

    [Fact]
    public void BackupNow_CreatesASnapshotFile()
    {
        _db.Settings.Set("hotkey", "Alt+Space");

        var backup = new DatabaseBackup(_db.Database, keepCount: 3);
        var path = backup.BackupNow();

        Assert.NotNull(path);
        Assert.True(File.Exists(path!));
    }

    [Fact]
    public void BackupNow_RotatesToKeepOnlyTheNewest()
    {
        const int keepCount = 2;
        var backup = new DatabaseBackup(_db.Database, keepCount: keepCount);

        // Four distinct snapshots (the timestamp has one-second resolution, so pace them).
        for (var i = 0; i < 4; i++)
        {
            Assert.NotNull(backup.BackupNow());
            Thread.Sleep(1100);
        }

        var files = Directory.GetFiles(backup.Folder, "deskpilot-*.db");
        Assert.Equal(keepCount, files.Length);
    }

    public void Dispose() => _db.Dispose();
}