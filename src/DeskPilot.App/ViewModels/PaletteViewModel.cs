using System.Collections.ObjectModel;
using System.IO;
using System.Windows.Input;
using DeskPilot.App.Services;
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

    /// <summary>Native icon for the file/folder, resolved lazily and cached.</summary>
    public System.Windows.Media.ImageSource? Icon { get; set; }

    /// <summary>Shortened parent folder of the item, for context without a long full path.</summary>
    public string Parent
    {
        get
        {
            var dir = System.IO.Path.GetDirectoryName(Result.Item.Path);
            if (string.IsNullOrWhiteSpace(dir))
            {
                return string.Empty;
            }

            var parts = dir.Split(
                System.IO.Path.DirectorySeparatorChar,
                StringSplitOptions.RemoveEmptyEntries);
            return parts.Length < 2
                ? dir
                : string.Join(System.IO.Path.DirectorySeparatorChar, parts[^2..]);
        }
    }

    /// <summary>Text plus highlight ranges, ready for the XAML converter.</summary>
    public Converters.HighlightRequest Highlight => new(Name, Highlights);

    /// <summary>Re-renders the row, e.g. after the colour theme changed.</summary>
    public void Refresh()
    {
        OnPropertyChanged(nameof(Highlight));
        OnPropertyChanged(nameof(Icon));
    }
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
    private readonly FileIconProvider _icons;
    private readonly ILogger<PaletteViewModel>? _logger;
    private CancellationTokenSource? _debounce;

    public PaletteViewModel(
        SearchService search,
        IProcessLauncher launcher,
        ItemsRepository items,
        FileIconProvider icons,
        ILogger<PaletteViewModel>? logger = null)
    {
        _search = search;
        _launcher = launcher;
        _items = items;
        _icons = icons;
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
            // No query yet: show recently used items instead of an empty list.
            IReadOnlyList<SearchResult> results = string.IsNullOrWhiteSpace(query)
                ? await LoadRecentAsync(tokenSource.Token)
                : await _search.SearchAsync(query, ResultLimit, tokenSource.Token);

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
            Results.Add(new ResultRow
            {
                Result = result,
                Icon = ResolveIcon(result)
            });
        }

        SelectedIndex = 0;
        StatusText = string.IsNullOrWhiteSpace(Query)
            ? (results.Count == 0 ? "Нет недавних элементов" : "Недавние элементы")
            : (results.Count == 0 ? "Ничего не найдено" : $"{results.Count} результат(ов)");
    }

    private System.Windows.Media.ImageSource? ResolveIcon(SearchResult result)
    {
        try
        {
            var path = result.Item.Path;
            return Directory.Exists(path) ? _icons.GetFolderIcon() : _icons.GetFileIcon(path);
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or IOException)
        {
            return null;
        }
    }

    private Task<IReadOnlyList<SearchResult>> LoadRecentAsync(CancellationToken token)
    {
        token.ThrowIfCancellationRequested();

        var now = DateTimeOffset.UtcNow;
        var items = _items.LoadAll()
            .Where(i => i.LastUsedUtc is not null)
            .OrderByDescending(i => i.LastUsedUtc)
            .Take(ResultLimit)
            .Select(i => new SearchResult
            {
                Item = i,
                Score = SearchScorer.FreshnessBonus(i.LastUsedUtc, now) + SearchScorer.UsageBonus(i.UseCount),
                Match = MatchKind.None,
                Highlights = []
            })
            .ToList();

        return Task.FromResult<IReadOnlyList<SearchResult>>(items);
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

    /// <summary>
    /// Ctrl+Shift+C: copy the full path of the selected item to the clipboard. Meant for a
    /// file manager workflow — copying an item's location costs nothing but is very handy.
    /// </summary>
    [RelayCommand]
    private void CopyPath()
    {
        var row = Current();
        if (row is null)
        {
            return;
        }

        try
        {
            System.Windows.Clipboard.SetText(row.Path);
            StatusText = "Путь скопирован в буфер обмена";
        }
        catch (System.Runtime.InteropServices.COMException)
        {
            StatusText = "Буфер обмена занят другим приложением";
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
