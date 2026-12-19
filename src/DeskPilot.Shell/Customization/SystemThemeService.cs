using System.IO;
using System.Runtime.Versioning;
using Microsoft.Win32;

namespace DeskPilot.Shell.Customization;

/// <summary>
/// Reads and toggles the Windows light/dark appearance for the current user. The setting
/// lives under <c>HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize</c> and
/// is writable without administrative rights. Changing it updates the shell and most apps
/// almost immediately; a few legacy programs pick it up on their next start.
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class SystemThemeService
{
    private static readonly string PersonalizeKeyPath =
        @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

    /// <summary><c>AppsUseLightTheme</c> controls the appearance of applications (inkl. the title
    /// bar colouring). <c>SystemUsesLightTheme</c> controls the shell (taskbar, Start menu).</summary>
    internal const string AppsUseLightTheme = "AppsUseLightTheme";
    internal const string SystemUsesLightTheme = "SystemUsesLightTheme";

    /// <summary>
    /// Reads a single DWORD value from the Personalize key. Missing or malformed values fall
    /// back to <paramref name="fallback"/>, so a fresh machine never errors out.
    /// </summary>
    private static int ReadDword(string name, int fallback)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(PersonalizeKeyPath);
            return key?.GetValue(name) is int value ? value : fallback;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            return fallback;
        }
    }

    /// <summary>True when apps should use the light theme (0 = dark, 1 = light).</summary>
    public bool GetAppsLightTheme() => ReadDword(AppsUseLightTheme, fallback: 1) != 0;

    /// <summary>True when the Windows shell should use the light theme.</summary>
    public bool GetSystemLightTheme() => ReadDword(SystemUsesLightTheme, fallback: 1) != 0;

    /// <summary>True when both apps and the shell currently agree.</summary>
    public bool IsCurrentlyLight() => GetAppsLightTheme() && GetSystemLightTheme();

    /// <summary>
    /// Sets <c>AppsUseLightTheme</c> and <c>SystemUsesLightTheme</c> to one value (both are
    /// changed so the appearance stays coherent). Follows the user's own choice; never
    /// touches anything outside the current user's key.
    /// </summary>
    public bool SetLightTheme(bool light)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(PersonalizeKeyPath, writable: true)
                            ?? Registry.CurrentUser.CreateSubKey(PersonalizeKeyPath);
            if (key is null)
            {
                return false;
            }

            var value = light ? 1 : 0;
            key.SetValue(AppsUseLightTheme, value, RegistryValueKind.DWord);
            key.SetValue(SystemUsesLightTheme, value, RegistryValueKind.DWord);
            return true;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or System.Security.SecurityException or IOException)
        {
            return false;
        }
    }
}