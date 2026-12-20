using System.IO;
using System.Windows;
using DeskPilot.App.ViewModels;
using DeskPilot.Core.Configuration;
using DeskPilot.Core.Services;
using DeskPilot.Rules;
using DeskPilot.Rules.Models;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Executes commands forwarded from a second instance or coming from the command line:
/// <c>copy-path</c> copies the path to the clipboard, <c>search</c> opens the palette with a
/// pre-filled query, <c>organize</c> runs the enabled rules over a single file and
/// <c>OpenPalette</c> just shows the palette.
/// </summary>
public sealed class AppCommandHandler
{
    private readonly ITrayCommands _tray;
    private readonly PaletteViewModel _palette;
    private readonly RuleStore _store;
    private readonly RulePlanner _planner;
    private readonly RuleRunner _runner;
    private readonly IRootsProvider _roots;
    private readonly ILogger<AppCommandHandler>? _logger;

    public AppCommandHandler(
        ITrayCommands tray,
        PaletteViewModel palette,
        RuleStore store,
        RulePlanner planner,
        RuleRunner runner,
        IRootsProvider roots,
        ILogger<AppCommandHandler>? logger = null)
    {
        _tray = tray;
        _palette = palette;
        _store = store;
        _planner = planner;
        _runner = runner;
        _roots = roots;
        _logger = logger;
    }

    /// <summary>
    /// Handles a command on the UI thread, without throwing.
    /// </summary>
    public void Handle(AppCommand command)
    {
        ArgumentNullException.ThrowIfNull(command);

        try
        {
            switch (command.Kind)
            {
                case CommandKind.CopyPath when command.HasPayload:
                    CopyPath(command.Payload!);
                    break;

                case CommandKind.CopyPath:
                    _tray.OpenPalette();
                    break;

                case CommandKind.Search:
                    OpenSearch(command.Payload ?? string.Empty);
                    break;

                case CommandKind.Organize when command.HasPayload:
                    Organize(command.Payload!);
                    break;

                case CommandKind.Organize:
                    _tray.OpenPalette();
                    break;

                default:
                    _tray.OpenPalette();
                    break;
            }
        }
        catch (Exception ex)
        {
            _logger?.LogError(ex, "Failed to handle command {Command}.", command);
            _tray.OpenPalette();
        }
    }

    /// <summary>
    /// Handles a command and exits afterwards (used only by the primary launch with the
    /// <c>--copy-path</c> flag, so the CLI call can be used in scripts).
    /// </summary>
    public void HandleAndExit(AppCommand command)
    {
        Handle(command);

        if (command.Kind == CommandKind.CopyPath)
        {
            // The copy itself has already happened; stop the app on a delayed loop so the
            // clipboard write is flushed before the process exits.
            System.Windows.Application.Current?.Dispatcher.BeginInvoke(
                () => System.Windows.Application.Current?.Shutdown(),
                System.Windows.Threading.DispatcherPriority.ApplicationIdle);
        }
    }

    private static void CopyPath(string path)
    {
        try
        {
            Clipboard.SetText(path);
        }
        catch (System.Runtime.InteropServices.COMException)
        {
            // Clipboard is busy; the palette is still opened so the user can copy it manually.
        }
    }

    private void OpenSearch(string query)
    {
        _tray.OpenPalette();
        // The palette view model clears the query when it is shown; the forwarded query is
        // applied after the palette becomes visible so it is not wiped by the reset.
        System.Windows.Application.Current?.Dispatcher.BeginInvoke(() =>
        {
            _palette.Query = query;
        }, System.Windows.Threading.DispatcherPriority.Input);
    }

    private void Organize(string path)
    {
        var full = NormalizePath(path);
        if (full is null || !File.Exists(full))
        {
            _tray.OpenPalette();
            return;
        }

        var rules = _store.LoadAll(out var broken).Where(r => r.Enabled).ToList();
        if (rules.Count == 0)
        {
            _tray.OpenPalette();
            return;
        }

        var roots = _roots.Roots;
        if (roots.Count == 0)
        {
            _tray.OpenPalette();
            return;
        }

        var now = DateTimeOffset.UtcNow;
        var operations = new List<PlannedOperation>();

        foreach (var rule in rules)
        {
            var facts = FileFacts.TryCreate(full);
            if (facts is not null)
            {
                operations.AddRange(_planner.Plan(rule, new[] { facts }, roots, now));
            }
        }

        var executable = operations.Count(o => o.IsExecutable);
        if (executable == 0)
        {
            _logger?.LogInformation("Organize: no matching rule for {Path}.", full);
            _tray.OpenPalette();
            return;
        }

        var job = new RuleJob(operations, DryRun: false) { Source = "context-menu" };
        if (_runner.Enqueue(job))
        {
            _logger?.LogInformation(
                "Organize enqueued {Count} operation(s) for {Path}.",
                executable,
                full);
        }

        // A background run does not need the main window; keep it quiet.
    }

    private static string? NormalizePath(string path)
    {
        try
        {
            var expanded = Environment.ExpandEnvironmentVariables(path);
            return string.IsNullOrWhiteSpace(expanded)
                ? null
                : Path.GetFullPath(expanded).TrimEnd('\\');
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        {
            return null;
        }
    }
}