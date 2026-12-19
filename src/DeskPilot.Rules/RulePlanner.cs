using DeskPilot.Core.Security;
using DeskPilot.Rules.Models;

namespace DeskPilot.Rules;

/// <summary>
/// Turns rules plus a set of candidate files into a list of planned operations. Every
/// operation is validated before it is planned: the source must be inside an allowed root,
/// the destination folder must be allowed too, and nothing may be deleted.
/// </summary>
/// <remarks>
/// The planner never touches the file system apart from existence checks, which makes it
/// safe to run for a dry-run preview.
/// </remarks>
public sealed class RulePlanner
{
    private readonly PathGuard _guard;

    public RulePlanner(PathGuard guard)
    {
        ArgumentNullException.ThrowIfNull(guard);
        _guard = guard;
    }

    /// <summary>
    /// Plans <paramref name="rule"/> for every file in <paramref name="files"/>. Files that
    /// do not match are simply absent from the result.
    /// </summary>
    public IReadOnlyList<PlannedOperation> Plan(
        FileRule rule,
        IEnumerable<FileFacts> files,
        IReadOnlyList<string> allowedRoots,
        DateTimeOffset now)
    {
        ArgumentNullException.ThrowIfNull(rule);
        ArgumentNullException.ThrowIfNull(files);
        ArgumentNullException.ThrowIfNull(allowedRoots);

        var operations = new List<PlannedOperation>();
        var takenDestinations = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var facts in files)
        {
            if (!RuleMatcher.Matches(rule, facts, now))
            {
                continue;
            }

            operations.Add(PlanOne(rule, facts, allowedRoots, now, takenDestinations));
        }

        return operations;
    }

    private PlannedOperation PlanOne(
        FileRule rule,
        FileFacts facts,
        IReadOnlyList<string> allowedRoots,
        DateTimeOffset now,
        HashSet<string> takenDestinations)
    {
        if (!_guard.IsAllowed(facts.Path, allowedRoots))
        {
            return Reject(rule, facts, facts.Path, "файл вне разрешённых корней");
        }

        var action = rule.Action;

        if (action.Type == RuleActionType.Move && string.IsNullOrWhiteSpace(action.Target))
        {
            return Reject(rule, facts, facts.Path, "не задана целевая папка");
        }

        var fileName = NameTemplate.Build(action, facts, now);
        if (fileName is null)
        {
            return Reject(rule, facts, facts.Path, "шаблон имени дал недопустимое имя");
        }

        var destinationFolder = action.Type == RuleActionType.Move
            ? ExpandMoveTarget(action.Target!, facts, now)
            : Path.GetDirectoryName(facts.Path) ?? string.Empty;

        if (string.IsNullOrWhiteSpace(destinationFolder))
        {
            return Reject(rule, facts, facts.Path, "не удалось определить папку назначения");
        }

        string folder;
        try
        {
            folder = Path.GetFullPath(destinationFolder).TrimEnd('\\');
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        {
            return Reject(rule, facts, facts.Path, "некорректный путь назначения");
        }

        if (!_guard.IsAllowed(folder, allowedRoots))
        {
            return Reject(rule, facts, folder, "папка назначения вне разрешённых корней");
        }

        var destination = Path.Combine(folder, fileName);

        // A rename that produces the same path is a no-op, not a conflict.
        if (string.Equals(destination, facts.Path, StringComparison.OrdinalIgnoreCase))
        {
            return Reject(rule, facts, facts.Path, "имя не изменится");
        }

        var unique = NameTemplate.ResolveConflict(
            fileName,
            candidate =>
            {
                var full = Path.Combine(folder, candidate);
                return File.Exists(full)
                       || Directory.Exists(full)
                       || takenDestinations.Contains(full);
            });

        destination = Path.Combine(folder, unique);
        takenDestinations.Add(destination);

        return new PlannedOperation
        {
            Rule = rule,
            Facts = facts,
            SourcePath = facts.Path,
            DestinationPath = destination
        };
    }

    private static string ExpandMoveTarget(string target, FileFacts facts, DateTimeOffset now)
    {
        if (!target.Contains(NameTemplate.YearToken, StringComparison.OrdinalIgnoreCase)
            && !target.Contains(NameTemplate.MonthToken, StringComparison.OrdinalIgnoreCase))
        {
            return target;
        }

        return NameTemplate.ExpandFolder(target, facts, now) ?? target;
    }

    private static PlannedOperation Reject(FileRule rule, FileFacts facts, string destination, string reason) =>
        new()
        {
            Rule = rule,
            Facts = facts,
            SourcePath = facts.Path,
            DestinationPath = destination,
            SkipReason = reason
        };
}
