namespace DeskPilot.Core.Services;

/// <summary>
/// Resolves a Windows shortcut (.lnk) to its target. Implemented with Shell COM in
/// <c>DeskPilot.Shell</c> so that indexing stays platform-neutral.
/// </summary>
public interface IShortcutResolver
{
    /// <summary>
    /// Returns the resolved target of <paramref name="shortcutPath"/>, or <c>null</c> when
    /// the file is not a shortcut or cannot be read.
    /// </summary>
    ShortcutTarget? Resolve(string shortcutPath);
}

/// <summary>
/// Target of a shortcut: the executable (or document) plus its working directory.
/// </summary>
public sealed record ShortcutTarget
{
    public required string TargetPath { get; init; }

    public string? Arguments { get; init; }

    public string? WorkingDirectory { get; init; }
}
