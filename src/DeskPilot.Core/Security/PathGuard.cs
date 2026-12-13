namespace DeskPilot.Core.Security;

/// <summary>
/// Hard boundaries for anything DeskPilot is allowed to touch. The list is deliberately
/// short and absolute: no user setting can widen it.
/// </summary>
public sealed class PathGuard
{
    /// <summary>
    /// System locations that must never be watched, indexed or modified, no matter what the
    /// user configured. Compared case-insensitively on full directory boundaries.
    /// </summary>
    public static IReadOnlyList<string> ForbiddenRoots { get; } =
    [
        @"C:\Windows",
        @"C:\Program Files",
        @"C:\Program Files (x86)",
        @"C:\ProgramData\Microsoft\Windows\Start Menu",
        @"C:\$Recycle.Bin"
    ];

    private readonly string _profileDirectory;

    public PathGuard(string? profileDirectory = null)
    {
        _profileDirectory = profileDirectory
            ?? Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
    }

    /// <summary>
    /// True when <paramref name="path"/> sits inside a forbidden location. The check is done
    /// on directory boundaries so that <c>C:\WindowsApps</c> is not caught by <c>C:\Windows</c>.
    /// </summary>
    public bool IsForbidden(string? path)
    {
        if (string.IsNullOrWhiteSpace(path))
        {
            return true;
        }

        var full = Normalize(path);

        foreach (var forbidden in ForbiddenRoots)
        {
            if (StartsWithDirectory(full, Normalize(forbidden)))
            {
                return true;
            }
        }

        // Folders of other users live under the same C:\Users parent but outside our profile.
        var usersRoot = FindUsersRoot(full);
        if (usersRoot is not null && !StartsWithDirectory(full, Normalize(_profileDirectory)))
        {
            return true;
        }

        return false;
    }

    /// <summary>True when <paramref name="path"/> is inside <paramref name="root"/>.</summary>
    public bool IsInside(string? path, string? root)
    {
        if (string.IsNullOrWhiteSpace(path) || string.IsNullOrWhiteSpace(root))
        {
            return false;
        }

        return StartsWithDirectory(Normalize(path), Normalize(root));
    }

    /// <summary>
    /// True when <paramref name="path"/> may be acted upon: inside one of the configured roots
    /// and not inside a forbidden location.
    /// </summary>
    public bool IsAllowed(string? path, IReadOnlyList<string> roots)
    {
        ArgumentNullException.ThrowIfNull(roots);

        if (IsForbidden(path) || string.IsNullOrWhiteSpace(path))
        {
            return false;
        }

        var full = Normalize(path);

        foreach (var root in roots)
        {
            if (StartsWithDirectory(full, Normalize(root)))
            {
                return true;
            }
        }

        return false;
    }

    private static string? FindUsersRoot(string full)
    {
        const string marker = @"\users\";
        var index = full.IndexOf(marker, StringComparison.OrdinalIgnoreCase);
        if (index < 0)
        {
            return null;
        }

        var end = full.IndexOf('\\', index + marker.Length);
        return end < 0 ? full : full[..end];
    }

    private static bool StartsWithDirectory(string path, string directory)
    {
        if (!path.StartsWith(directory, StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }

        return path.Length == directory.Length || path[directory.Length] == '\\';
    }

    private static string Normalize(string path)
    {
        var trimmed = path.Trim().TrimEnd('\\');
        return trimmed.Length == 0 ? path.Trim() : trimmed;
    }
}
