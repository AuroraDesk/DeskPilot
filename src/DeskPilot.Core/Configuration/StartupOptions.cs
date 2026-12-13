namespace DeskPilot.Core.Configuration;

/// <summary>
/// Command line options resolved before the host is built.
/// </summary>
public sealed record StartupOptions
{
    /// <summary>Force the portable mode: data is stored next to the executable.</summary>
    public bool Portable { get; init; }

    /// <summary>Reset settings and the search index on startup.</summary>
    public bool Reset { get; init; }

    /// <summary>No command line flags were supplied.</summary>
    public static StartupOptions Default { get; } = new();
}
