namespace DeskPilot.Rules.Models;

/// <summary>What a rule does with a matching file.</summary>
public enum RuleActionType
{
    /// <summary>Move the file into another folder, renaming it on a conflict.</summary>
    Move,

    /// <summary>Rename the file in place, following a template.</summary>
    Rename
}

/// <summary>
/// The action part of a rule. <see cref="Template"/> accepts <c>{date}</c>, <c>{ext}</c> and
/// <c>{name}</c>.
/// </summary>
public sealed record RuleAction
{
    public RuleActionType Type { get; init; }

    /// <summary>Destination folder. Required for <see cref="RuleActionType.Move"/>.</summary>
    public string? Target { get; init; }

    /// <summary>File name template. Defaults to <c>{name}{ext}</c> when absent.</summary>
    public string? Template { get; init; }

    /// <summary>Template used when nothing is configured.</summary>
    public const string DefaultTemplate = "{name}{ext}";
}
