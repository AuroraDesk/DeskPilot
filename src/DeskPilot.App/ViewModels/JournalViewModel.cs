using System.Collections.ObjectModel;
using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using DeskPilot.Core.Services;
using DeskPilot.Data.Repositories;
using DeskPilot.Rules;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.ViewModels;

/// <summary>One journal row, with a checkbox for the selective rollback.</summary>
public sealed partial class JournalRowViewModel : ObservableObject
{
    public JournalRowViewModel(JournalEntry entry)
    {
        Entry = entry;
        _selected = !entry.Undone;
    }

    public JournalEntry Entry { get; }

    public string Time => Entry.TsUtc.ToLocalTime().ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture);

    public string OpText => Entry.Op switch
    {
        "move" => "перемещение",
        "rename" => "переименование",
        _ => Entry.Op
    };

    public string Source => Entry.Src;

    public string Destination => Entry.Dst ?? string.Empty;

    public string Status => Entry.Undone ? "отменено" : "активно";

    /// <summary>Only an applied change can be rolled back.</summary>
    public bool IsUndone => Entry.Undone;

    [ObservableProperty]
    private bool _selected;

    partial void OnSelectedChanged(bool value) =>
        OnPropertyChanged(nameof(CanToggle));

    /// <summary>Checkbox is disabled for rows that are already undone.</summary>
    public bool CanToggle => !IsUndone;
}

/// <summary>
/// Drives the journal screen: the list of applied changes, filters by date and by state, and
/// the selective rollback of the chosen entries.
/// </summary>
public sealed partial class JournalViewModel : ObservableObject
{
    private const int Limit = 500;

    private static readonly string[] DateFormats = ["yyyy-MM-dd", "dd.MM.yyyy", "dd.MM.yyyy HH:mm"];

    private readonly JournalRepository _journal;
    private readonly UndoService _undo;
    private readonly IRootsProvider _roots;
    private readonly ILogger<JournalViewModel>? _logger;

    public JournalViewModel(
        JournalRepository journal,
        UndoService undo,
        IRootsProvider roots,
        ILogger<JournalViewModel>? logger = null)
    {
        _journal = journal;
        _undo = undo;
        _roots = roots;
        _logger = logger;

        Reload();
    }

    public ObservableCollection<JournalRowViewModel> Entries { get; } = [];

    [ObservableProperty]
    private string _fromText = string.Empty;

    [ObservableProperty]
    private string _toText = string.Empty;

    /// <summary>True until the user turns off the "only active changes" filter.</summary>
    [ObservableProperty]
    private bool _onlyActive = true;

    [ObservableProperty]
    private string _statusText = string.Empty;

    [ObservableProperty]
    private string _summaryText = string.Empty;

    /// <summary>Reloads the list through the current filters.</summary>
    [RelayCommand]
    private void Reload()
    {
        var from = ParseDate(FromText, endOfDay: false);
        var to = ParseDate(ToText, endOfDay: true);

        if (from is null && !string.IsNullOrWhiteSpace(FromText))
        {
            StatusText = $"Дата «с» разобрана не была. Формат: {DateFormats[0]}.";
            return;
        }

        if (to is null && !string.IsNullOrWhiteSpace(ToText))
        {
            StatusText = $"Дата «по» разобрана не была. Формат: {DateFormats[0]}.";
            return;
        }

        var entries = _journal.LoadRecent(
            from?.ToUnixTimeSeconds(),
            to?.ToUnixTimeSeconds(),
            Limit,
            OnlyActive ? false : null);

        Entries.Clear();
        foreach (var entry in entries)
        {
            Entries.Add(new JournalRowViewModel(entry));
        }

        var total = _journal.Count();
        var active = _journal.Count(undone: false);

        SummaryText = $"Показано: {Entries.Count}. Всего в журнале: {total}, активных: {active}.";
        StatusText = string.Empty;
    }

    /// <summary>Checks every shown row that can still be rolled back.</summary>
    [RelayCommand]
    private void SelectAllVisible()
    {
        foreach (var row in Entries)
        {
            if (row.CanToggle)
            {
                row.Selected = true;
            }
        }
    }

    /// <summary>Clears every check.</summary>
    [RelayCommand]
    private void ClearSelection()
    {
        foreach (var row in Entries)
        {
            row.Selected = false;
        }
    }

    /// <summary>Rolls back the newest applied change.</summary>
    [RelayCommand]
    private void UndoLast()
    {
        var report = _undo.UndoLast(_roots.Roots);

        if (report.Entries.Count == 0)
        {
            StatusText = "Откатывать нечего: активных записей нет.";
            return;
        }

        Report(report);
    }

    /// <summary>Rolls back the rows the user checked, newest first.</summary>
    [RelayCommand]
    private void UndoSelected()
    {
        var chosen = Entries.Where(r => r.Selected && !r.IsUndone).Select(r => r.Entry).ToList();

        if (chosen.Count == 0)
        {
            StatusText = "Ничего не выбрано. Отметьте строки галочками.";
            return;
        }

        var report = _undo.UndoSelected(chosen, _roots.Roots);
        Report(report);
    }

    private void Report(UndoReport report)
    {
        Reload();

        StatusText =
            $"Откат: возвращено {report.UndoneCount}, пропущено {report.SkippedCount}, ошибок {report.FailedCount}.";

        foreach (var line in report.Entries)
        {
            if (line.Result == UndoResult.Undone)
            {
                _logger?.LogInformation(
                    "Rollback applied ({Op}): {Destination} -> {Source}",
                    line.Entry.Op,
                    line.Entry.Dst,
                    line.Entry.Src);
            }
            else if (line.Result == UndoResult.Failed)
            {
                _logger?.LogError(
                    "Rollback failed ({Op}): {Destination} -> {Source}: {Message}",
                    line.Entry.Op,
                    line.Entry.Dst,
                    line.Entry.Src,
                    line.Message);
            }
            else
            {
                _logger?.LogInformation(
                    "Rollback skipped ({Op}): {Destination}: {Message}",
                    line.Entry.Op,
                    line.Entry.Dst,
                    line.Message);
            }
        }

        foreach (var line in report.Entries)
        {
            if (line.Result != UndoResult.Undone && !string.IsNullOrWhiteSpace(line.Message))
            {
                StatusText += $" ({line.Entry.Op}: {line.Message})";
                break;
            }
        }
    }

    private static DateTimeOffset? ParseDate(string? text, bool endOfDay)
    {
        if (string.IsNullOrWhiteSpace(text))
        {
            return null;
        }

        if (DateTimeOffset.TryParseExact(
                text.Trim(),
                DateFormats,
                CultureInfo.InvariantCulture,
                DateTimeStyles.None,
                out var parsed))
        {
            return endOfDay ? parsed.Date.AddDays(1).AddSeconds(-1) : parsed;
        }

        return null;
    }
}
