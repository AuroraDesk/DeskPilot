namespace DeskPilot.Core.Services;

/// <summary>
/// The folders whose contents are indexed and searched. Implementations raise
/// <see cref="Changed"/> after a successful update so that watchers and caches can react.
/// </summary>
public interface IRootsProvider
{
    /// <summary>Absolute paths currently watched, in display order.</summary>
    IReadOnlyList<string> Roots { get; }

    /// <summary>Raised after the root list changed.</summary>
    event EventHandler<RootsChangedEventArgs>? Changed;

    /// <summary>Replaces the whole list. Invalid paths are dropped, duplicates collapsed.</summary>
    IReadOnlyList<string> SetRoots(IEnumerable<string> paths);

    /// <summary>Reloads the list from the backing store.</summary>
    IReadOnlyList<string> Reload();
}

/// <summary>
/// Payload of <see cref="IRootsProvider.Changed"/>.
/// </summary>
public sealed record RootsChangedEventArgs(IReadOnlyList<string> Added, IReadOnlyList<string> Removed)
{
    public static RootsChangedEventArgs Empty { get; } = new([], []);
}
