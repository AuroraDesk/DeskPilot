using DeskPilot.Core.Security;
using DeskPilot.Data.Repositories;

namespace DeskPilot.Rules;

/// <summary>
/// Rolls journal entries back. Entries are undone newest first, so a chain of changes on the
/// same file unwinds in the only order that works. An entry is marked undone only after the
/// file is actually back in place; a failed or refused rollback stays active for a retry.
/// </summary>
public sealed class UndoService
{
    private readonly JournalRepository _journal;
    private readonly PathGuard _guard;

    public UndoService(JournalRepository journal, PathGuard guard)
    {
        ArgumentNullException.ThrowIfNull(journal);
        ArgumentNullException.ThrowIfNull(guard);

        _journal = journal;
        _guard = guard;
    }

    /// <summary>
    /// Undoes the given entries, newest first. <paramref name="roots"/> is the current
    /// whitelist; a path outside it is never touched.
    /// </summary>
    public UndoReport UndoSelected(IReadOnlyList<JournalEntry> entries, IReadOnlyList<string> roots)
    {
        ArgumentNullException.ThrowIfNull(entries);
        ArgumentNullException.ThrowIfNull(roots);

        var reports = new List<UndoEntryReport>(entries.Count);

        foreach (var entry in entries.OrderByDescending(e => e.Id))
        {
            if (entry.Undone)
            {
                reports.Add(UndoEntryReport.Of(entry, UndoResult.Skipped, "уже отменено"));
                continue;
            }

            var operation = CreateOperation(entry, roots);
            if (operation is null)
            {
                reports.Add(UndoEntryReport.Of(entry, UndoResult.Skipped, $"неизвестная операция «{entry.Op}»"));
                continue;
            }

            var outcome = operation.Undo();

            if (outcome.Result == UndoResult.Undone)
            {
                _journal.MarkUndone(entry.Id);
            }

            reports.Add(UndoEntryReport.Of(entry, outcome.Result, outcome.Message));
        }

        return new UndoReport(reports);
    }

    /// <summary>Undoes the newest active entry. Returns an empty report when there is none.</summary>
    public UndoReport UndoLast(IReadOnlyList<string> roots)
    {
        ArgumentNullException.ThrowIfNull(roots);

        var last = _journal.LoadActive(1);
        return last.Count == 0 ? new UndoReport([]) : UndoSelected(last, roots);
    }

    private IUndoableOperation? CreateOperation(JournalEntry entry, IReadOnlyList<string> roots) =>
        entry.Op is "move" or "rename" ? new FileUndoOperation(entry, _guard, roots) : null;
}
