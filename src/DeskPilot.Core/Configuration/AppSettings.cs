namespace DeskPilot.Core.Configuration;

/// <summary>
/// Colour scheme of the windows.
/// </summary>
public enum AppTheme
{
    Dark = 0,
    Light = 1
}

/// <summary>
/// User preferences persisted in the <c>settings</c> table. Kept as an immutable record so
/// that a change always produces a new instance and the UI can diff it.
/// </summary>
public sealed record AppSettings
{
    /// <summary>Hotkey used to show the palette. Never changes without an explicit consent.</summary>
    public const string DefaultHotkey = "Ctrl+Space";

    /// <summary>Default interval for the automatic rules run, in hours.</summary>
    public const int DefaultRuleIntervalHours = 1;

    /// <summary>Default interval for the database backup, in days.</summary>
    public const int DefaultBackupIntervalDays = 1;

    /// <summary>
    /// Extensions indexed from the watched folders. Deliberately a small, useful set: the
    /// palette must not turn into a full disk index.
    /// </summary>
    public static readonly IReadOnlyList<string> DefaultFileExtensions =
    [
        ".exe", ".lnk", ".bat", ".cmd", ".msc",
        ".txt", ".md", ".csv", ".json", ".xml",
        ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".pdf",
        ".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".svg",
        ".zip", ".7z", ".rar"
    ];

    /// <summary>Fallbacks used when nothing is stored yet.</summary>
    public static readonly IReadOnlyList<string> DefaultRoots =
    [
        "Downloads",
        "Desktop",
        "Documents"
    ];

    /// <summary>The palette hotkey, for example <c>Ctrl+Space</c> or <c>Alt+Space</c>.</summary>
    public string Hotkey { get; init; } = DefaultHotkey;

    /// <summary>Window colour scheme.</summary>
    public AppTheme Theme { get; init; } = AppTheme.Dark;

    /// <summary>
    /// Folder names inside the user profile that are watched for files, resolved to their
    /// real paths on startup.
    /// </summary>
    public IReadOnlyList<string> Roots { get; init; } = DefaultRoots;

    /// <summary>File extensions indexed from <see cref="Roots"/>.</summary>
    public IReadOnlyList<string> FileExtensions { get; init; } = DefaultFileExtensions;

    /// <summary>How often the enabled rules run automatically, in hours.</summary>
    public int RuleIntervalHours { get; init; } = DefaultRuleIntervalHours;

    /// <summary>How often a database backup is taken, in days.</summary>
    public int BackupIntervalDays { get; init; } = DefaultBackupIntervalDays;

    public static AppSettings Default { get; } = new();
}
