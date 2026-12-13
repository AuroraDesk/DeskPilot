using DeskPilot.Core.Services;
using DeskPilot.Indexing;
using DeskPilot.Search.Providers;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Performs the initial Start Menu scan shortly after startup and refreshes the search
/// cache when it finishes.
/// </summary>
public sealed class StartupIndexService : IHostedService
{
    private readonly IStartMenuIndexer _indexer;
    private readonly AppsSearchProvider _provider;
    private readonly ILogger<StartupIndexService>? _logger;
    private CancellationTokenSource? _cts;
    private Task? _work;

    public StartupIndexService(
        IStartMenuIndexer indexer,
        AppsSearchProvider provider,
        ILogger<StartupIndexService>? logger = null)
    {
        _indexer = indexer;
        _provider = provider;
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
        try
        {
            var count = await _indexer.RebuildAsync(token).ConfigureAwait(false);
            _provider.Invalidate();
            _logger?.LogInformation("Initial index ready: {Count} apps.", count);
        }
        catch (OperationCanceledException)
        {
            // Shutting down.
        }
        catch (Exception ex)
        {
            _logger?.LogError(ex, "Initial indexing failed.");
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
}
