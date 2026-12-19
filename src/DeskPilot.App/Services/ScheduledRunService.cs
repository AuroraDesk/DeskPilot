using System.IO;
using DeskPilot.Core.Services;
using DeskPilot.Rules;
using DeskPilot.Rules.Models;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Runs the enabled rules on a schedule in the background, so files keep getting organised even
/// when nobody opens the rules window. The interval is read from the current settings on every
/// tick, so a change in the "Расписание" tab takes effect without a restart. A run never
/// overlaps the previous one, and a failure is logged, not rethrown.
/// </summary>
public sealed class ScheduledRunService : IHostedService, IDisposable
{
    /// <summary>How often the scheduler wakes up to decide whether it is time to run.</summary>
    internal static readonly TimeSpan Tick = TimeSpan.FromMinutes(1);

    private readonly RuleStore _store;
    private readonly RulePlanner _planner;
    private readonly RuleRunner _runner;
    private readonly IRootsProvider _roots;
    private readonly AppSettingsService _settings;
    private readonly ILogger<ScheduledRunService>? _logger;

    private CancellationTokenSource? _cts;
    private Task? _work;

    public ScheduledRunService(
        RuleStore store,
        RulePlanner planner,
        RuleRunner runner,
        IRootsProvider roots,
        AppSettingsService settings,
        ILogger<ScheduledRunService>? logger = null)
    {
        ArgumentNullException.ThrowIfNull(store);
        ArgumentNullException.ThrowIfNull(planner);
        ArgumentNullException.ThrowIfNull(runner);
        ArgumentNullException.ThrowIfNull(roots);
        ArgumentNullException.ThrowIfNull(settings);

        _store = store;
        _planner = planner;
        _runner = runner;
        _roots = roots;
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
        // Run shortly after startup too, not only after a full interval.
        TryRunOnce();

        using var timer = new PeriodicTimer(Tick);
        var lastRunUtc = DateTime.UtcNow;

        try
        {
            while (await timer.WaitForNextTickAsync(token).ConfigureAwait(false))
            {
                var interval = TimeSpan.FromHours(Math.Max(1, _settings.Current.RuleIntervalHours));

                if (DateTime.UtcNow - lastRunUtc >= interval)
                {
                    TryRunOnce();
                    lastRunUtc = DateTime.UtcNow;
                }
            }
        }
        catch (OperationCanceledException)
        {
            // Shutting down.
        }
    }

    private void TryRunOnce()
    {
        try
        {
            var rules = _store.LoadAll(out var broken);
            if (broken.Count > 0)
            {
                _logger?.LogWarning("Scheduled run: {Count} unreadable rule(s) skipped.", broken.Count);
            }

            var enabled = rules.Where(r => r.Enabled).ToList();
            if (enabled.Count == 0)
            {
                _logger?.LogDebug("Scheduled run: no enabled rules.");
                return;
            }

            var roots = _roots.Roots;
            if (roots.Count == 0)
            {
                _logger?.LogDebug("Scheduled run: no watched folders.");
                return;
            }

            var candidates = CollectCandidates(roots);
            if (candidates.Count == 0)
            {
                _logger?.LogDebug("Scheduled run: no candidate files.");
                return;
            }

            var now = DateTimeOffset.UtcNow;
            var operations = new List<PlannedOperation>();
            foreach (var rule in enabled)
            {
                operations.AddRange(_planner.Plan(rule, candidates, roots, now));
            }

            var executable = operations.Count(o => o.IsExecutable);
            if (executable == 0)
            {
                _logger?.LogInformation("Scheduled run: nothing to apply ({Rules} rules).", enabled.Count);
                return;
            }

            if (_runner.Enqueue(new RuleJob(operations, DryRun: false) { Source = "scheduled" }))
            {
                _logger?.LogInformation(
                    "Scheduled run enqueued {Count} operation(s) from {Rules} rule(s).",
                    executable,
                    enabled.Count);
            }
            else
            {
                _logger?.LogWarning("Scheduled run: queue is closed, job not accepted.");
            }
        }
        catch (Exception ex)
        {
            _logger?.LogError(ex, "Scheduled run failed.");
        }
    }

    private static List<FileFacts> CollectCandidates(IReadOnlyList<string> roots)
    {
        var facts = new List<FileFacts>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var root in roots)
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

                    if (!seen.Add(file) || FileFacts.TryCreate(file) is not { } fact)
                    {
                        continue;
                    }

                    facts.Add(fact);
                }
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // One unreadable root must not abort the run.
            }
        }

        return facts;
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