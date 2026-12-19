using System.IO;
using DeskPilot.Data;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Takes a database snapshot shortly after startup and then on a schedule read live from the
/// settings (so a change in the "Расписание" tab applies without a restart). Runs in the
/// background; a failed backup is logged, never rethrown.
/// </summary>
public sealed class BackupHostedService : IHostedService, IDisposable
{
    /// <summary>How often the backup scheduler decides whether it is time to run.</summary>
    internal static readonly TimeSpan Tick = TimeSpan.FromMinutes(1);

    private readonly DatabaseBackup _backup;
    private readonly AppSettingsService _settings;
    private readonly ILogger<BackupHostedService>? _logger;

    private CancellationTokenSource? _cts;
    private Task? _work;

    public BackupHostedService(
        DatabaseBackup backup,
        AppSettingsService settings,
        ILogger<BackupHostedService>? logger = null)
    {
        ArgumentNullException.ThrowIfNull(backup);
        ArgumentNullException.ThrowIfNull(settings);

        _backup = backup;
        _settings = settings;
        _logger = logger;
    }

    public Task StartAsync(CancellationToken cancellationToken)
    {
        _cts = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
        _work = Task.Run(() => RunAsync(_cts.Token), CancellationToken.None);
        return Task.CompletedTask;
    }

    private async Task RunAsync(CancellationToken token)
    {
        TryBackup();
        var lastRunUtc = DateTime.UtcNow;

        using var timer = new PeriodicTimer(Tick);

        try
        {
            while (await timer.WaitForNextTickAsync(token).ConfigureAwait(false))
            {
                var interval = TimeSpan.FromDays(Math.Max(1, _settings.Current.BackupIntervalDays));

                if (DateTime.UtcNow - lastRunUtc >= interval)
                {
                    TryBackup();
                    lastRunUtc = DateTime.UtcNow;
                }
            }
        }
        catch (OperationCanceledException)
        {
            // Shutting down.
        }
    }

    private void TryBackup()
    {
        try
        {
            var path = _backup.BackupNow();
            if (path is not null)
            {
                _logger?.LogInformation("Database backup written: {Path}", path);
            }
            else
            {
                _logger?.LogWarning("Database backup failed; no new snapshot.");
            }
        }
        catch (Exception ex)
        {
            _logger?.LogError(ex, "Unexpected database backup error.");
        }
    }

    public async Task StopAsync(CancellationToken cancellationToken)
    {
        _cts?.Cancel();

        if (_work is not null)
        {
            try
            {
                await _work.ConfigureAwait(false);
            }
            catch (Exception)
            {
                // Best effort.
            }
        }

        _cts?.Dispose();
    }

    public void Dispose()
    {
        _cts?.Dispose();
    }
}