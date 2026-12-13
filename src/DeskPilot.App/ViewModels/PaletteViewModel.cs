using System.Collections.ObjectModel;
using System.Windows.Input;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using DeskPilot.Core.Search;
using DeskPilot.Core.Services;
using DeskPilot.Data.Repositories;
using DeskPilot.Search;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.ViewModels;

/// <summary>
/// A search hit prepared for display, including the highlight ranges for its name.
/// </summary>
public sealed class ResultRow : ObservableObject
{
    public required SearchResult Result { get; init; }

    public string Name => Result.Item.Name;

    public string Path => Result.Item.Path;

    public IReadOnlyList<MatchRange> Highlights => Result.Highlights;

    /// <summary>Text plus highlight ranges, ready for the XAML converter.</summary>
    public Converters.HighlightRequest Highlight => new(Name, Highlights);

    /// <summary>Re-renders the row, e.g. after the colour theme changed.</summary>
    public void Refresh() => OnPropertyChanged(nameof(Highlight));
}

/// <summary>
/// Drives the command palette: query input, ranked results and the two activation actions.
/// </summary>
public partial class PaletteViewModel : ObservableObject
{
    private const int ResultLimit = 30;
    private const int DebounceMilliseconds = 120;

    private readonly SearchService _search;
    private readonly IProcessLauncher _launcher;
    private readonly ItemsRepository _items;
    private readonly ILogger<PaletteViewModel>? _logger;
    private CancellationTokenSource? _debounce;

    public PaletteViewModel(
        SearchService search,
        IProcessLauncher launcher,
        ItemsRepository items,
        ILogger<PaletteViewModel>? logger = null)
    {
        _search = search;
        _launcher = launcher;
        _items = items;
        _logger = logger;
    }

    public ObservableCollection<ResultRow> Results { get; } = [];

    [ObservableProperty]
    private string _query = string.Empty;

    [ObservableProperty]
    private int _selectedIndex;

    [ObservableProperty]
    private bool _isBusy;

    [ObservableProperty]
    private string _statusText = string.Empty;

    /// <summary>
    /// Raised when the palette should hide itself (Escape, or after a successful launch).
    /// </summary>
    public event EventHandler? RequestClose;

    /// <summary>Kicks off a debounced search whenever the query changes.</summary>
    partial void OnQueryChanged(string value)
    {
        if (SearchCommand.CanExecute(null))
        {
            SearchCommand.Execute(null);
        }
    }

    /// <summary>Clears the query and the results; called every time the palette is shown.</summary>
    [RelayCommand]
    private void Reset()
    {
        _debounce?.Cancel();
        Query = string.Empty;
        Results.Clear();
        SelectedIndex = 0;
        StatusText = string.Empty;
    }

    /// <summary>Runs the search, debounced so that typing stays responsive.</summary>
    [RelayCommand]
    private async Task SearchAsync()
    {
        _debounce?.Cancel();
        var tokenSource = new CancellationTokenSource();
        _debounce = tokenSource;

        try
        {
            // Deliberately no ConfigureAwait(false): the continuation must stay on the
            // dispatcher thread because it mutates the bound ObservableCollection.
            await Task.Delay(DebounceMilliseconds, tokenSource.Token);
        }
        catch (OperationCanceledException)
        {
            return;
        }

        var query = Query;
        IsBusy = true;

        try
        {
            var results = await _search.SearchAsync(query, ResultLimit, tokenSource.Token);

            if (!tokenSource.Token.IsCancellationRequested)
            {
                Apply(results);
            }
        }
        catch (OperationCanceledException)
        {
            // Superseded by a newer query.
        }
        finally
        {
            if (!tokenSource.Token.IsCancellationRequested)
            {
                IsBusy = false;
            }
        }
    }

    private void Apply(IReadOnlyList<SearchResult> results)
    {
        Results.Clear();
        foreach (var result in results)
        {
            Results.Add(new ResultRow { Result = result });
        }

        SelectedIndex = 0;
        StatusText = results.Count == 0
            ? "Ничего не найдено"
            : $"{results.Count} результат(ов)";
    }

    /// <summary>Enter: launch the selected item.</summary>
    [RelayCommand]
    private void Activate()
{
        var row = Current();
        if (row is null)
        {
            _logger?.LogWarning("Activate: no row selected (index={Index}, count={Count}).",
                SelectedIndex, Results.Count);
            return;
        }

        _logger?.LogInformation("Launching {Path}", row.Path);

        if (_launcher.TryLaunch(row.Path, out var error))
        {
            _ = TryRecordUsageAsync(row);
            RequestClose?.Invoke(this, EventArgs.Empty);
        }
        else
        {
            _logger?.LogError("Launch failed for {Path}: {Error}", row.Path, error);
            StatusText = error ?? "Не удалось запустить";
        }
    }

    /// <summary>Ctrl+Enter: open the containing folder.</summary>
    [RelayCommand]
    private void OpenFolder()
    {
        var row = Current();
        if (row is null)
        {
            return;
        }

        if (!_launcher.TryOpenContainingFolder(row.Path, out var error))
        {
            StatusText = error ?? "Не удалось открыть папку";
        }
    }

    /// <summary>Escape: hide the palette.</summary>
    [RelayCommand]
    private void Close() => RequestClose?.Invoke(this, EventArgs.Empty);

    /// <summary>Re-renders every row; used after a colour theme switch.</summary>
    public void RefreshHighlights()
    {
        foreach (var row in Results)
        {
            row.Refresh();
        }
    }

    private ResultRow? Current() =>
        SelectedIndex >= 0 && SelectedIndex < Results.Count ? Results[SelectedIndex] : null;

    private async Task TryRecordUsageAsync(ResultRow row)
    {
        try
        {
            if (row.Result.Item.Id > 0)
            {
                await _items.RecordUsageAsync(row.Result.Item.Id, DateTimeOffset.UtcNow);
            }
        }
        catch (Exception)
        {
            // Usage stats are best-effort and must never block the launch.
        }
    }
}
