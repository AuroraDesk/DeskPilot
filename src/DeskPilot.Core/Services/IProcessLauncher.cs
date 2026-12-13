namespace DeskPilot.Core.Services;

/// <summary>
/// Starts processes and opens folders through the Windows shell.
/// </summary>
public interface IProcessLauncher
{
    /// <summary>
    /// Launches <paramref name="path"/> with ShellExecute (documents, .lnk and .exe all work).
    /// </summary>
    bool TryLaunch(string path, out string? error);

    /// <summary>Opens the folder that contains <paramref name="path"/> in Explorer.</summary>
    bool TryOpenContainingFolder(string path, out string? error);
}
