using System.Collections.ObjectModel;
using System.IO;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using DeskPilot.App.Services;
using DeskPilot.Core.Services;
using DeskPilot.Rules;
using DeskPilot.Rules.Models;
using Microsoft.Win32;

namespace DeskPilot.App.ViewModels;

/// <summary>One rule as shown in the rules list.</summary>
public sealed partial class RuleRowViewModel : ObservableObject
{
    private readonly RuleStore _store;

    public RuleRowViewModel(FileRule rule, RuleStore store)
    {
        Rule = rule;
        _store = store;
        _enabled = rule.Enabled;
    }

    public FileRule Rule { get; }

    public long Id => Rule.Id;

    public string Name => Rule.Name;

    public string Description => Rule.Describe();

    public string ConditionText => RuleConditionText.Format(Rule.Condition);

    [ObservableProperty]
    private bool _enabled;

    partial void OnEnabledChanged(bool value)
    {
        if (Rule.Id > 0)
        {
            _store.SetEnabled(Rule.Id, value);
        }
    }
}

/// <summary>One line of the dry-run / execution preview.</summary>
public sealed partial class PreviewRow : ObservableObject
{
    public required string RuleName { get; init; }

    public required string Source { get; init; }

    public required string Destination { get; init; }

    /// <summary>Why the operation will not run; empty when it will.</summary>
    public string? Reason { get; init; }

    /// <summary>Whether the file system would actually change.</summary>
    public bool IsBlocked => !string.IsNullOrWhiteSpace(Reason);

    /// <summary>Shows the reason line only for blocked operations.</summary>
    public System.Windows.Visibility ReasonVisibility =>
        IsBlocked ? System.Windows.Visibility.Visible : System.Windows.Visibility.Collapsed;
}

/// <summary>
/// Drives the rules screen: the list of rules, a dry-run preview, import and export.
/// </summary>
public sealed partial class RulesViewModel : ObservableObject
{
    private readonly RuleStore _store;
    private readonly RulePlanner _planner;
    private readonly RuleRunner _runner;
    private readonly IRootsProvider _roots;

    public RulesViewModel(
        RuleStore store,
        RulePlanner planner,
        RuleRunner runner,
        IRootsProvider roots)
    {
        _store = store;
        _planner = planner;
        _runner = runner;
        _roots = roots;

        _runner.JobCompleted += OnJobCompleted;

        Reload();
    }

    /// <summary>Called on the executor's worker thread.</summary>
    private void OnJobCompleted(object? sender, JobReport report)
    {
        var dispatcher = System.Windows.Application.Current?.Dispatcher;
        if (dispatcher is null)
        {
            return;
        }

        dispatcher.BeginInvoke(() =>
        {
            Preview.Clear();
            foreach (var line in report.Reports)
            {
                Preview.Add(new PreviewRow
                {
                    RuleName = line.Operation.Rule.Name,
                    Source = line.Operation.SourcePath,
                    Destination = line.Operation.DestinationPath,
                    Reason = line.Result switch
                    {
                        OperationResult.Applied => null,
                        OperationResult.Failed => "ошибка: " + (line.Message ?? "не удалось выполнить"),
                        _ => line.Message
                    }
                });
            }

            Reload();
            StatusText =
                $"Готово: применено {report.AppliedCount}, пропущено {report.SkippedCount}, ошибок {report.FailedCount}.";
        });
    }

    public ObservableCollection<RuleRowViewModel> Rules { get; } = [];

    public ObservableCollection<PreviewRow> Preview { get; } = [];

    [ObservableProperty]
    private int _selectedIndex = -1;

    /// <summary>True until the user turns off the "don't apply anything" switch.</summary>
    [ObservableProperty]
    private bool _isDryRun = true;

    [ObservableProperty]
    private string _statusText = string.Empty;

    [ObservableProperty]
    private string _previewSummary = string.Empty;

    /// <summary>Reloads the list from the database.</summary>
    [RelayCommand]
    private void Reload()
    {
        var rules = _store.LoadAll(out var problems);

        Rules.Clear();
        foreach (var rule in rules)
        {
            Rules.Add(new RuleRowViewModel(rule, _store));
        }

        SelectedIndex = Rules.Count > 0 ? 0 : -1;

        StatusText = problems.Count > 0
            ? $"Пропущено правил: {problems.Count}. {problems[0]}"
            : $"Правил: {Rules.Count}";
    }

    /// <summary>Enables or disables the selected rule.</summary>
    [RelayCommand]
    private void ToggleSelected()
    {
        var row = Selected();
        if (row is null)
        {
            return;
        }

        row.Enabled = !row.Enabled;
        StatusText = $"{row.Name}: {(row.Enabled ? "включено" : "выключено")}";
    }

    /// <summary>Deletes the selected rule.</summary>
    [RelayCommand]
    private void DeleteSelected()
    {
        var row = Selected();
        if (row is null)
        {
            return;
        }

        if (row.Id > 0)
        {
            _store.Delete(row.Id);
        }

        Rules.Remove(row);
        SelectedIndex = Rules.Count > 0 ? 0 : -1;
        StatusText = $"Удалено правило: {row.Name}";
    }

    /// <summary>
    /// Runs every enabled rule over the files in the watched folders and either shows what
    /// would happen (dry-run) or queues the changes for the executor.
    /// </summary>
    [RelayCommand]
    private void Run()
    {
        Preview.Clear();
        PreviewSummary = string.Empty;

        var rules = Rules.Where(r => r.Enabled).Select(r => r.Rule).ToList();
        if (rules.Count == 0)
        {
            StatusText = "Нет включённых правил.";
            return;
        }

        var roots = _roots.Roots;
        if (roots.Count == 0)
        {
            StatusText = "Не задано ни одной папки — добавьте их в настройках.";
            return;
        }

        var candidates = CollectCandidates();
        if (candidates.Count == 0)
        {
            StatusText = "В папках нет файлов.";
            return;
        }

        var now = DateTimeOffset.UtcNow;
        var operations = new List<PlannedOperation>();

        foreach (var rule in rules)
        {
            operations.AddRange(_planner.Plan(rule, candidates, roots, now));
        }

        foreach (var operation in operations)
        {
            Preview.Add(new PreviewRow
            {
                RuleName = operation.Rule.Name,
                Source = operation.SourcePath,
                Destination = operation.DestinationPath,
                Reason = operation.SkipReason
            });
        }

        var executable = operations.Count(o => o.IsExecutable);
        var skipped = operations.Count - executable;

        if (IsDryRun)
        {
            PreviewSummary = $"Проверка без применения: {executable} к изменению, {skipped} пропущено.";
            StatusText = "Режим dry-run: файлы не тронуты.";
            return;
        }

        if (executable == 0)
        {
            PreviewSummary = "Нечего применять.";
            StatusText = "Нет операций для выполнения.";
            return;
        }

        var queued = _runner.Enqueue(new RuleJob(operations, DryRun: false) { Source = "rules-window" });

        PreviewSummary = queued
            ? $"Поставлено в очередь: {executable} операций."
            : "Очередь закрыта, задание не принято.";

        StatusText = queued ? "Выполняется…" : "Очередь закрыта.";
    }

    /// <summary>Writes the current rules to a JSON file.</summary>
    [RelayCommand]
    private void Export()
    {
        try
        {
            var dialog = new SaveFileDialog
            {
                Title = "Экспорт правил",
                Filter = "JSON (*.json)|*.json|Все файлы (*.*)|*.*",
                FileName = "deskpilot-rules.json",
                DefaultExt = ".json"
            };

            if (dialog.ShowDialog() != true)
            {
                return;
            }

            var rules = Rules.Select(r => r.Rule).ToList();
            File.WriteAllText(dialog.FileName, RuleJson.SerializeList(rules));

            StatusText = $"Экспортировано правил: {rules.Count}.";
        }
        catch (Exception ex)
        {
            StatusText = $"Экспорт не удался: {ex.Message}";
        }
    }

    /// <summary>Reads rules from a JSON file and adds them to the list.</summary>
    [RelayCommand]
    private void Import()
    {
        try
        {
            var dialog = new OpenFileDialog
            {
                Title = "Импорт правил",
                Filter = "JSON (*.json)|*.json|Все файлы (*.*)|*.*"
            };

            if (dialog.ShowDialog() != true)
            {
                return;
            }

            var json = File.ReadAllText(dialog.FileName);

            if (!RuleJson.TryParseList(json, out var imported, out var error))
            {
                StatusText = $"Импорт отклонён: {error}";
                return;
            }

            var added = 0;
            foreach (var rule in imported ?? [])
            {
                // Imported rules never carry over an id from another database.
                var id = _store.Add(rule with { Id = 0 });
                Rules.Add(new RuleRowViewModel(rule with { Id = id }, _store));
                added++;
            }

            SelectedIndex = Rules.Count - 1;
            StatusText = $"Импортировано правил: {added}.";
        }
        catch (Exception ex)
        {
            StatusText = $"Импорт не удался: {ex.Message}";
        }
    }

    private RuleRowViewModel? Selected() =>
        SelectedIndex >= 0 && SelectedIndex < Rules.Count ? Rules[SelectedIndex] : null;

    /// <summary>
    /// Candidate files: everything inside the watched folders, capped so that the preview
    /// stays responsive.
    /// </summary>
    private IReadOnlyList<FileFacts> CollectCandidates()
    {
        var facts = new List<FileFacts>();

        // A watched folder may sit inside another one (Desktop and a subfolder of it), so the
        // same file can be reached twice. Keep one entry per path.
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var root in _roots.Roots)
        {
            if (!Directory.Exists(root))
            {
                continue;
            }

            try
            {
                foreach (var file in Directory.EnumerateFiles(root, "*", new EnumerationOptions
                {
                    RecurseSubdirectories = true,
                    IgnoreInaccessible = true,
                    AttributesToSkip = FileAttributes.System | FileAttributes.ReparsePoint
                }))
                {
                    if (facts.Count >= RuleRunner.MaxPreviewFiles)
                    {
                        return facts;
                    }

                    if (!seen.Add(file))
                    {
                        continue;
                    }

                    var created = FileFacts.TryCreate(file);
                    if (created is not null)
                    {
                        facts.Add(created);
                    }
                }
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                StatusText = $"Не удалось прочитать {root}: {ex.Message}";
            }
        }

        return facts;
    }
}
