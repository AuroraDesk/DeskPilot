using DeskPilot.Core.Services;
using DeskPilot.Rules;
using DeskPilot.Rules.Models;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Application-side wrapper around <see cref="RuleExecutor"/>: keeps the whitelist in sync
/// with the configured roots, logs every report and exposes a single place to enqueue jobs.
/// </summary>
public sealed class RuleRunner : IDisposable
{
    /// <summary>Upper bound on files inspected by one preview, so the UI stays responsive.</summary>
    public const int MaxPreviewFiles = 20_000;

    private readonly RuleExecutor _executor;
    private readonly IRootsProvider _roots;
    private readonly ILogger<RuleRunner>? _logger;

    public RuleRunner(RuleExecutor executor, IRootsProvider roots, ILogger<RuleRunner>? logger = null)
    {
        ArgumentNullException.ThrowIfNull(executor);
        ArgumentNullException.ThrowIfNull(roots);

        _executor = executor;
        _roots = roots;
        _logger = logger;

        _executor.Roots = _roots.Roots;
        _executor.JobCompleted += OnJobCompleted;
        _roots.Changed += OnRootsChanged;
    }

    /// <summary>Raised after a job finishes, on the executor's worker thread.</summary>
    public event EventHandler<JobReport>? JobCompleted;

    /// <summary>Queues a job; returns false when the queue is closed.</summary>
    public bool Enqueue(RuleJob job) => _executor.Enqueue(job);

    private void OnRootsChanged(object? sender, RootsChangedEventArgs e) => _executor.Roots = _roots.Roots;

    private void OnJobCompleted(object? sender, JobReport report)
    {
        foreach (var line in report.Reports)
        {
            if (line.Result == OperationResult.Failed)
            {
                _logger?.LogError(
                    "Rule operation failed ({Op}): {Source} -> {Destination}: {Message}",
                    line.Operation.ActionType,
                    line.Operation.SourcePath,
                    line.Operation.DestinationPath,
                    line.Message);
            }
            else if (line.Result == OperationResult.Applied)
            {
                _logger?.LogInformation(
                    "Rule operation applied ({Op}): {Source} -> {Destination}",
                    line.Operation.ActionType,
                    line.Operation.SourcePath,
                    line.Operation.DestinationPath);
            }
            else if (line.Result == OperationResult.Skipped)
            {
                _logger?.LogInformation(
                    "Rule operation skipped: {Source}: {Reason}",
                    line.Operation.SourcePath,
                    line.Message);
            }
        }

        JobCompleted?.Invoke(this, report);
    }

    public void Dispose()
    {
        _executor.JobCompleted -= OnJobCompleted;
        _roots.Changed -= OnRootsChanged;
    }
}
