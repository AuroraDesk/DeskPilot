namespace DeskPilot.Core.Models;

/// <summary>
/// Kind of an indexed entry. Stored in <c>items.kind</c>.
/// </summary>
public enum ItemKind
{
    /// <summary>An application shortcut (.lnk) from the Start Menu.</summary>
    App,

    /// <summary>A file discovered inside one of the indexed folders.</summary>
    File
}

/// <summary>
/// A single searchable entry persisted in the <c>items</c> table.
/// </summary>
public sealed record SearchItem
{
    public long Id { get; init; }

    public ItemKind Kind { get; init; }

    /// <summary>Full path. Unique across the index; for apps this is the .lnk file.</summary>
    public required string Path { get; init; }

    /// <summary>Display name, e.g. "Visual Studio Code" for a shortcut.</summary>
    public required string Name { get; init; }

    /// <summary>Lower-case <see cref="Name"/>, precomputed for case-insensitive lookups.</summary>
    public required string NameLower { get; init; }

    /// <summary>File extension including the dot, lower-case. Empty when absent.</summary>
    public string Ext { get; init; } = string.Empty;

    public DateTimeOffset? LastUsedUtc { get; init; }

    public int UseCount { get; init; }
}
