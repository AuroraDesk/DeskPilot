namespace DeskPilot.Core.Configuration;

/// <summary>
/// A single command that a second DeskPilot process hands to the already running instance.
/// Commands arrive either from the command line (<c>--copy-path</c>, positional paths) or from
/// a <c>deskpilot://</c> URL; both are normalised into this type before being forwarded.
/// </summary>
public sealed record AppCommand
{
    /// <summary>No extra action: just open the palette (or the main window).</summary>
    public static readonly AppCommand OpenPalette = new(CommandKind.OpenPalette);

    /// <summary>Nothing needs doing; the launch was only about waking the process up.</summary>
    public static readonly AppCommand None = new(CommandKind.None);

    private AppCommand(CommandKind kind)
    {
        Kind = kind;
    }

    public AppCommand(CommandKind kind, string payload)
    {
        Kind = kind;
        Payload = payload;
    }

    public CommandKind Kind { get; }

    /// <summary>Path or query text, depending on <see cref="Kind"/>.</summary>
    public string? Payload { get; }

    public bool HasPayload => !string.IsNullOrWhiteSpace(Payload);

    public static AppCommand CopyPath(string path) => new(CommandKind.CopyPath, path);

    public static AppCommand Search(string query) => new(CommandKind.Search, query);

    public static AppCommand Organize(string path) => new(CommandKind.Organize, path);

    public override string ToString() => Kind switch
    {
        CommandKind.CopyPath => $"copy-path: {Payload}",
        CommandKind.Search => $"search: {Payload}",
        CommandKind.Organize => $"organize: {Payload}",
        _ => Kind.ToString()
    };
}

/// <summary>What a forwarded command should do in the primary instance.</summary>
public enum CommandKind
{
    None = 0,
    OpenPalette = 1,
    CopyPath = 2,
    Search = 3,
    Organize = 4
}