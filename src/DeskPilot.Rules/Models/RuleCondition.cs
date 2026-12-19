using System.Text.Json.Serialization;

namespace DeskPilot.Rules.Models;

/// <summary>
/// The condition part of a rule. Every property is optional; a rule with no conditions at
/// all matches nothing, which is safer than matching everything by accident.
/// </summary>
public sealed record RuleCondition
{
    /// <summary>
    /// File extensions the file must have, with or without the leading dot. Compared
    /// case-insensitively.
    /// </summary>
    public IReadOnlyList<string>? Ext { get; init; }

    /// <summary>Regular expression matched against the file name.</summary>
    public string? NameRegex { get; init; }

    /// <summary>The file name must begin with this text, case-insensitive.</summary>
    public string? NameStartsWith { get; init; }

    /// <summary>The file name must end with this text, case-insensitive.</summary>
    public string? NameEndsWith { get; init; }

    /// <summary>Size bounds in bytes.</summary>
    public SizeCondition? SizeBytes { get; init; }

    /// <summary>Age bounds in days.</summary>
    public ModifiedDaysCondition? ModifiedDays { get; init; }

    /// <summary>The file must sit under one of these folders.</summary>
    public IReadOnlyList<string>? PathUnder { get; init; }

    /// <summary>True when the rule carries no condition at all.</summary>
    [JsonIgnore]
    public bool IsEmpty =>
        (Ext is null or { Count: 0 }) &&
        string.IsNullOrWhiteSpace(NameRegex) &&
        string.IsNullOrWhiteSpace(NameStartsWith) &&
        string.IsNullOrWhiteSpace(NameEndsWith) &&
        SizeBytes is null &&
        ModifiedDays is null &&
        (PathUnder is null or { Count: 0 });
}

/// <summary>Size bounds, both exclusive.</summary>
public sealed record SizeCondition
{
    public long? Gt { get; init; }

    public long? Lt { get; init; }
}

/// <summary>Age bounds in days, both exclusive.</summary>
public sealed record ModifiedDaysCondition
{
    public int? Gt { get; init; }

    public int? Lt { get; init; }
}
