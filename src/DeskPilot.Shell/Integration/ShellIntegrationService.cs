using System.IO;
using System.Runtime.Versioning;
using Microsoft.Win32;

namespace DeskPilot.Shell.Integration;

/// <summary>
/// Installs and removes the user-scope Windows integration wired to <c>deskpilot://</c>:
/// <list type="bullet">
///   <item>a URL protocol (<c>deskpilot://copy?path=…</c>, <c>deskpilot://search?q=…</c>,
///   <c>deskpilot://organize?path=…</c>, plain <c>deskpilot://</c> opens the palette);</item>
///   <item>a "Copy path with DeskPilot" / "DeskPilot" context menu entry for every file and
///   folder, and a "SendTo" shortcut;</item>
///   <item>an <c>App Paths</c> entry so the executable can be addressed by name from Run/URLs.</item>
/// </list>
/// Everything is written under <c>HKCU</c>, so no administrator rights are required. The URL
/// protocol, the context menu and SendTo all launch the app with <c>--url</c>; the primary
/// instance (single-instance guard) forwards the rest.
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class ShellIntegrationService
{
    public const string UrlScheme = "deskpilot";

    /// <summary>Registry value prefix under <c>HKCU\Software\Classes</c> used by this app.</summary>
    private const string ClassesRoot = @"Software\Classes";

    private static readonly string UrlKeyPath = $@"{ClassesRoot}\{UrlScheme}";
    private static readonly string UrlCommandPath = $@"{UrlKeyPath}\shell\open\command";
    private static readonly string FileContextPath = $@"{ClassesRoot}\*\shell\DeskPilot\command";
    private static readonly string DirectoryContextPath = $@"{ClassesRoot}\Directory\shell\DeskPilot\command";
    private static readonly string BackgroundContextPath = $@"{ClassesRoot}\Directory\Background\shell\DeskPilot\command";
    private static readonly string AppPathsKey = $@"{ClassesRoot}\Applications\DeskPilot.exe\shell\open\command";

    /// <summary>True when the URL protocol and the context menu entries are present.</summary>
    public bool IsInstalled =>
        ReadString(UrlCommandPath) is not null &&
        ReadString(FileContextPath) is not null &&
        ReadString(DirectoryContextPath) is not null;

    /// <summary>
    /// Writes the registry entries. The command line keeps the executable path and the
    /// subcommand it was installed with; <c>deskpilot://</c> URLs are passed via
    /// <c>--url</c> so the primary instance can parse them after single-instance forwarding.
    /// </summary>
    public bool Install(string? executablePath = null)
    {
        var exe = ResolveExecutable(executablePath);
        if (exe is null)
        {
            return false;
        }

        try
        {
            // URL protocol: deskpilot://, deskpilot://search?q=..., etc.
            WriteString(UrlKeyPath, string.Empty, UrlScheme);
            WriteString($@"{UrlKeyPath}\DefaultIcon", string.Empty, $"\"{exe}\",0");
            WriteString(UrlCommandPath, string.Empty, $"\"{exe}\" --url \"%1\"");

            // Context menu: file, folder and folder background.
            WriteString(FileContextPath, string.Empty, $"\"{exe}\" --copy-path \"%1\"");
            WriteString($@"{ClassesRoot}\*\shell\DeskPilot", string.Empty, "Скопировать путь с DeskPilot");
            WriteString(DirectoryContextPath, string.Empty, $"\"{exe}\" --copy-path \"%1\"");
            WriteString($@"{ClassesRoot}\Directory\shell\DeskPilot", string.Empty, "Скопировать путь с DeskPilot");
            WriteString(BackgroundContextPath, string.Empty, $"\"{exe}\" --url deskpilot://");
            WriteString($@"{ClassesRoot}\Directory\Background\shell\DeskPilot", string.Empty, "DeskPilot — открыть палитру");

            // App Paths: let Run/URLs resolve "DeskPilot.exe" by name.
            WriteString(AppPathsKey, string.Empty, $"\"{exe}\" \"%1\"");

            return true;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            return false;
        }
    }

    /// <summary>Removes all entries this service has written.</summary>
    public void Uninstall()
    {
        try
        {
            DeleteTree(UrlKeyPath);
            DeleteTree($@"{ClassesRoot}\*\shell\DeskPilot");
            DeleteTree($@"{ClassesRoot}\Directory\shell\DeskPilot");
            DeleteTree($@"{ClassesRoot}\Directory\Background\shell\DeskPilot");
            DeleteTree($@"{ClassesRoot}\Applications\DeskPilot.exe");
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            // Uninstall is best-effort.
        }
    }

    /// <summary>
    /// Creates the SendTo shortcut. The <c>SendTo</c> folder is inside the user profile, so no
    /// elevation is needed either. Returns the shortcut path when created.
    /// </summary>
    public string? CreateSendToShortcut(string? executablePath = null)
    {
        var exe = ResolveExecutable(executablePath);
        if (exe is null)
        {
            return null;
        }

        try
        {
            var sendTo = Environment.GetFolderPath(Environment.SpecialFolder.SendTo);
            if (string.IsNullOrWhiteSpace(sendTo))
            {
                return null;
            }

            var shortcutPath = Path.Combine(sendTo, "DeskPilot.lnk");
            var shell = new ShellLinkWriter(exe, arguments: "--copy-path", description: "Скопировать путь с DeskPilot");
            if (shell.TryWrite(shortcutPath))
            {
                return shortcutPath;
            }

            return null;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or IOException)
        {
            return null;
        }
    }

    /// <summary>Removes the SendTo shortcut if it exists.</summary>
    public void RemoveSendToShortcut()
    {
        try
        {
            var sendTo = Environment.GetFolderPath(Environment.SpecialFolder.SendTo);
            if (string.IsNullOrWhiteSpace(sendTo))
            {
                return;
            }

            var shortcutPath = Path.Combine(sendTo, "DeskPilot.lnk");
            if (File.Exists(shortcutPath))
            {
                File.Delete(shortcutPath);
            }
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or IOException)
        {
            // Best-effort.
        }
    }

    private static string? ResolveExecutable(string? explicitPath)
    {
        if (!string.IsNullOrWhiteSpace(explicitPath) && File.Exists(explicitPath))
        {
            return Path.GetFullPath(explicitPath);
        }

        var processPath = Environment.ProcessPath;
        return !string.IsNullOrWhiteSpace(processPath) && File.Exists(processPath)
            ? Path.GetFullPath(processPath)
            : null;
    }

    private static string? ReadString(string path)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(path);
            return key?.GetValue(string.Empty) as string;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            return null;
        }
    }

    private static void WriteString(string path, string name, string value)
    {
        using var key = Registry.CurrentUser.CreateSubKey(path);
        key?.SetValue(name, value, RegistryValueKind.String);
    }

    private static void DeleteTree(string path)
    {
        try
        {
            Registry.CurrentUser.DeleteSubKeyTree(path, throwOnMissingSubKey: false);
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            // Subkeys can be in use; best-effort removal.
        }
    }
}