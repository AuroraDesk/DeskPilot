using DeskPilot.Core.Models;

namespace DeskPilot.Rules.Models;

/// <summary>
/// A whole rule: identity, the enable flag and the two halves of the logic.
/// </summary>
public sealed record FileRule
{
    /// <summary>Database row id, or 0 for a rule that is not stored yet.</summary>
    public long Id { get; init; }

    public required string Name { get; init; }

    public bool Enabled { get; init; } = true;

    public required RuleCondition Condition { get; init; }

    public required RuleAction Action { get; init; }

    public DateTimeOffset CreatedUtc { get; init; }

    /// <summary>Short human readable summary, used in the UI and in the log.</summary>
    public string Describe()
    {
        var what = Action.Type == RuleActionType.Move
            ? $"переместить в {Action.Target}"
            : $"переименовать в {Action.Template ?? RuleAction.DefaultTemplate}";

        return $"{Name}: {what}";
    }
}

/// <summary>
/// The facts about one file that the matcher looks at. Built by the executor from
/// <see cref="FileInfo"/>; keeping it as a plain record makes the matcher testable.
/// </summary>
public sealed record FileFacts
{
    public required string Path { get; init; }

    public required string Name { get; init; }

    /// <summary>Extension including the dot, lower-case; empty when absent.</summary>
    public required string Ext { get; init; }

    public long SizeBytes { get; init; }

    public DateTimeOffset ModifiedUtc { get; init; }

    /// <summary>
    /// Builds the facts for a real file. Returns null when the file cannot be read, which
    /// the caller treats as "skip this file".
    /// </summary>
    public static FileFacts? TryCreate(string path)
    {
        try
        {
            var info = new FileInfo(path);
            if (!info.Exists)
            {
                return null;
            }

            return new FileFacts
            {
                Path = info.FullName,
                Name = info.Name,
                Ext = info.Extension.ToLowerInvariant(),
                SizeBytes = info.Length,
                ModifiedUtc = info.LastWriteTimeUtc
            };
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    /// <summary>Age of the file in whole days, rounded down.</summary>
    public int AgeInDays(DateTimeOffset now)
    {
        var age = now - ModifiedUtc;
        return age <= TimeSpan.Zero ? 0 : (int)age.TotalDays;
    }

    public SearchItem ToSearchItem() => new()
    {
        Kind = ItemKind.File,
        Path = Path,
        Name = Name,
        NameLower = Name.ToLowerInvariant(),
        Ext = Ext
    };
}
