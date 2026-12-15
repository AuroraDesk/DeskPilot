using DeskPilot.Rules.Models;

namespace DeskPilot.Rules;

/// <summary>
/// A unit of work handed to <see cref="RuleExecutor"/>.
/// </summary>
/// <param name="Operations">Already planned and validated operations.</param>
/// <param name="DryRun">
/// When true nothing is changed on disk; the executor only reports what would happen.
/// </param>
public sealed record RuleJob(IReadOnlyList<PlannedOperation> Operations, bool DryRun)
{
    /// <summary>Where the job came from; used in the log and in the UI.</summary>
    public string Source { get; init; } = "manual";
}

/// <summary>Outcome of one operation.</summary>
public enum OperationResult
{
    /// <summary>The change was applied.</summary>
    Applied,

    /// <summary>Nothing was changed because the job was a dry-run.</summary>
    Simulated,

    /// <summary>The operation was refused, e.g. the destination appeared in the meantime.</summary>
    Skipped,

    /// <summary>The operation failed; the journal entry was marked undone.</summary>
    Failed
}

/// <summary>One line of the execution report.</summary>
public sealed record OperationReport(
    PlannedOperation Operation,
    OperationResult Result,
    string? Message)
{
    public static OperationReport Of(PlannedOperation operation, OperationResult result, string? message = null)
        => new(operation, result, message);
}

/// <summary>Outcome of a whole job.</summary>
public sealed record JobReport
{
    public required IReadOnlyList<OperationReport> Reports { get; init; }

    public bool DryRun { get; init; }

    public int AppliedCount => Reports.Count(r => r.Result is OperationResult.Applied or OperationResult.Simulated);

    public int FailedCount => Reports.Count(r => r.Result == OperationResult.Failed);

    public int SkippedCount => Reports.Count(r => r.Result == OperationResult.Skipped);
}
