using DeskPilot.Core.Services;
using DeskPilot.Indexing;
using DeskPilot.Search.Providers;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Owns both indexes: the Start Menu scan and the folder index with its watchers. Also
/// invalidates the search caches whenever the underlying data changes.
/// </summary>
public sealed class IndexHostedService : IHostedService, IDisposable
{
    private readonly IStartMenuIndexer _startMenu;
    private readonly IFolderIndexer _folders;
    private readonly IRootsProvider _roots;
    private readonly AppsSearchProvider _apps;
    private readonly FilesSearchProvider _files;
    private readonly ILogger<IndexHostedService>? _logger;

    private CancellationTokenSource? _cts;
    private Task? _work;

    public IndexHostedService(
        IStartMenuIndexer startMenu,
        IFolderIndexer folders,
        IRootsProvider roots,
        AppsSearchProvider apps,
        FilesSearchProvider files,
        ILogger<IndexHostedService>? logger = null)
    {
        _startMenu = startMenu;
        _folders = folders;
        _roots = roots;
        _apps = apps;
        _files = files;
        _logger = logger;

        _startMenu.IndexChanged += OnIndexChanged;
        _folders.IndexChanged += OnIndexChanged;
        _roots.Changed += OnRootsChanged;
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
            var apps = await _startMenu.RebuildAsync(token).ConfigureAwait(false);
            var files = await _folders.RebuildAsync(token).ConfigureAwait(false);

            _apps.Invalidate();
            _files.Invalidate();

            _folders.StartWatching();

            _logger?.LogInformation(
                "Initial index ready: {Apps} apps, {Files} files.",
                apps,
                files);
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

    private void OnIndexChanged(object? sender, EventArgs e)
    {
        _apps.Invalidate();
        _files.Invalidate();
    }

    private async void OnRootsChanged(object? sender, RootsChangedEventArgs e)
    {
        if (_cts is null || _cts.IsCancellationRequested)
        {
            return;
        }

        try
        {
            // New or removed folders change what is in the index, so a full rescan is the
            // only correct answer.
            var files = await _folders.RebuildAsync(_cts.Token).ConfigureAwait(false);
            _folders.StartWatching();

            _files.Invalidate();
            _logger?.LogInformation(
                "Roots changed (+{Added} -{Removed}); {Files} files indexed.",
                e.Added.Count,
                e.Removed.Count,
                files);
        }
        catch (OperationCanceledException)
        {
            // Shutting down.
        }
        catch (Exception ex)
        {
            _logger?.LogError(ex, "Re-indexing after a roots change failed.");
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

        _folders.StopWatching();
        _cts?.Dispose();
    }

    public void Dispose()
    {
        _startMenu.IndexChanged -= OnIndexChanged;
        _folders.IndexChanged -= OnIndexChanged;
        _roots.Changed -= OnRootsChanged;
        _cts?.Dispose();
    }
}
