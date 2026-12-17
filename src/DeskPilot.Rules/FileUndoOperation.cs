using DeskPilot.Core.Security;
using DeskPilot.Data.Repositories;

namespace DeskPilot.Rules;

/// <summary>
/// Rolls one journal entry back: moves the file from <c>dst</c> to <c>src</c>. Used for both
/// <c>move</c> and <c>rename</c>; the difference is only in the wording.
/// </summary>
/// <remarks>
/// The rollback is refused when either path is outside the whitelist, when the file is not at
/// <c>dst</c> any more, or when <c>src</c> is occupied — overwriting would lose data. Nothing
/// is ever deleted.
/// </remarks>
public sealed class FileUndoOperation : IUndoableOperation
{
    private readonly JournalEntry _entry;
    private readonly PathGuard _guard;
    private readonly IReadOnlyList<string> _roots;

    public FileUndoOperation(JournalEntry entry, PathGuard guard, IReadOnlyList<string> roots)
    {
        ArgumentNullException.ThrowIfNull(entry);
        ArgumentNullException.ThrowIfNull(guard);
        ArgumentNullException.ThrowIfNull(roots);

        _entry = entry;
        _guard = guard;
        _roots = roots;
    }

    public string Description =>
        _entry.Op == "move"
            ? $"вернуть {_entry.Dst} в {_entry.Src}"
            : $"вернуть имя {_entry.Dst} на {_entry.Src}";

    public UndoOutcome Undo()
    {
        if (string.IsNullOrWhiteSpace(_entry.Dst))
        {
            return UndoOutcome.Fail("в записи журнала нет пути назначения");
        }

        if (!_guard.IsAllowed(_entry.Dst, _roots) || !_guard.IsAllowed(_entry.Src, _roots))
        {
            return UndoOutcome.Skip("путь вне белого списка");
        }

        if (!File.Exists(_entry.Dst))
        {
            return UndoOutcome.Skip("файл не найден на новом месте");
        }

        // Overwriting the original place would lose a file, so the rollback is refused.
        if (File.Exists(_entry.Src) || Directory.Exists(_entry.Src))
        {
            return UndoOutcome.Skip("исходное место занято");
        }

        try
        {
            File.Move(_entry.Dst, _entry.Src);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or DirectoryNotFoundException)
        {
            return UndoOutcome.Fail(ex.Message);
        }

        return UndoOutcome.Undone;
    }
}
