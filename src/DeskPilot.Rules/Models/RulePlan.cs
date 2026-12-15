using DeskPilot.Rules.Models;

namespace DeskPilot.Rules.Models;

/// <summary>
/// One planned change: what would happen to a single file. Produced by the planner in both
/// dry-run and real mode, so the preview always equals the execution.
/// </summary>
public sealed record PlannedOperation
{
    public required FileRule Rule { get; init; }

    public required FileFacts Facts { get; init; }

    /// <summary>Absolute source path.</summary>
    public required string SourcePath { get; init; }

    /// <summary>
    /// Absolute destination path. For a rename this is the source folder plus the new name;
    /// for a move it is the target folder plus the new name.
    /// </summary>
    public required string DestinationPath { get; init; }

    public RuleActionType ActionType => Rule.Action.Type;

    /// <summary>Why the operation was rejected, or null when it can run.</summary>
    public string? SkipReason { get; init; }

    /// <summary>True when the operation may be executed.</summary>
    public bool IsExecutable => SkipReason is null;
}

/// <summary>Result of planning a whole run.</summary>
public sealed record RulePlan
{
    public IReadOnlyList<PlannedOperation> Operations { get; init; } = [];

    public bool IsDryRun { get; init; }

    /// <summary>Operations that passed every check.</summary>
    public int ExecutableCount => Operations.Count(o => o.IsExecutable);

    /// <summary>Operations rejected by a guard.</summary>
    public int SkippedCount => Operations.Count(o => !o.IsExecutable);
}
