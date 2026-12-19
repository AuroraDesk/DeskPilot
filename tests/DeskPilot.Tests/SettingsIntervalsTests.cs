using DeskPilot.Core.Configuration;
using Xunit;

namespace DeskPilot.Tests;

public sealed class SettingsIntervalsTests : IDisposable
{
    private readonly TestDatabase _db = new();

    [Fact]
    public void RuleAndBackupIntervals_RoundTripThroughSettings()
    {
        var repo = _db.Settings;
        repo.Save(AppSettings.Default with { RuleIntervalHours = 6, BackupIntervalDays = 3 });

        var loaded = repo.Load();

        Assert.Equal(6, loaded.RuleIntervalHours);
        Assert.Equal(3, loaded.BackupIntervalDays);
    }

    [Fact]
    public void RuleAndBackupIntervals_FallBackToDefaultsWhenAbsent()
    {
        var repo = _db.Settings;
        repo.Save(AppSettings.Default);

        var loaded = repo.Load();

        Assert.Equal(AppSettings.DefaultRuleIntervalHours, loaded.RuleIntervalHours);
        Assert.Equal(AppSettings.DefaultBackupIntervalDays, loaded.BackupIntervalDays);
    }

    public void Dispose() => _db.Dispose();
}