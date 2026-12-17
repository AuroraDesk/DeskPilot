using DeskPilot.Data.Repositories;

namespace DeskPilot.Rules;

/// <summary>Outcome of undoing one journal entry.</summary>
public enum UndoResult
{
    /// <summary>The change was rolled back.</summary>
    Undone,

    /// <summary>The rollback was refused, for example the original place is taken.</summary>
    Skipped,

    /// <summary>The rollback failed; the entry stays active so it can be retried.</summary>
    Failed
}

/// <summary>Result of one rollback attempt, with a human readable reason.</summary>
public sealed record UndoOutcome(UndoResult Result, string? Message = null)
{
    public static UndoOutcome Undone { get; } = new(UndoResult.Undone);

    public static UndoOutcome Skip(string message) => new(UndoResult.Skipped, message);

    public static UndoOutcome Fail(string message) => new(UndoResult.Failed, message);
}

/// <summary>
/// A single journal entry that knows how to put the file back where it was. Implemented for
/// the two operations DeskPilot performs; nothing is ever deleted, only moved back.
/// </summary>
public interface IUndoableOperation
{
    /// <summary>What this operation would do, for the log and the UI.</summary>
    string Description { get; }

    /// <summary>Rolls the change back. Never throws: failures come back as <see cref="UndoOutcome.Fail"/>.</summary>
    UndoOutcome Undo();
}

/// <summary>One line of an undo run.</summary>
public sealed record UndoEntryReport(JournalEntry Entry, UndoResult Result, string? Message)
{
    public static UndoEntryReport Of(JournalEntry entry, UndoResult result, string? message = null)
        => new(entry, result, message);
}

/// <summary>Outcome of an undo run over a set of journal entries.</summary>
public sealed record UndoReport(IReadOnlyList<UndoEntryReport> Entries)
{
    public int UndoneCount => Entries.Count(e => e.Result == UndoResult.Undone);

    public int SkippedCount => Entries.Count(e => e.Result == UndoResult.Skipped);

    public int FailedCount => Entries.Count(e => e.Result == UndoResult.Failed);
}
