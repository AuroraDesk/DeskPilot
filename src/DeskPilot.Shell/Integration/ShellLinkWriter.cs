using System.IO;
using System.Runtime.InteropServices;
using System.Runtime.Versioning;
using DeskPilot.Shell.Shortcuts;

namespace DeskPilot.Shell.Integration;

/// <summary>
/// Writes a <c>.lnk</c> shortcut through the Shell COM interface (<c>IShellLinkW</c> +
/// <c>IPersistFile</c>). Used for the "Отправить → DeskPilot" item placed inside the user's
/// SendTo folder.
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class ShellLinkWriter
{
    private static readonly Guid ShellLinkClsid = new("00021401-0000-0000-C000-000000000046");

    private readonly string _targetPath;
    private readonly string? _arguments;
    private readonly string? _description;

    public ShellLinkWriter(string targetPath, string? arguments = null, string? description = null)
    {
        _targetPath = targetPath;
        _arguments = arguments;
        _description = description;
    }

    /// <summary>Creates the shortcut file; returns false when the COM object is unavailable.</summary>
    public bool TryWrite(string shortcutPath)
    {
        try
        {
            var type = Type.GetTypeFromCLSID(ShellLinkClsid)
                       ?? throw new InvalidOperationException("ShellLink COM class is unavailable.");

            var instance = Activator.CreateInstance(type)
                           ?? throw new InvalidOperationException("Activator.CreateInstance returned null.");

            try
            {
                if (instance is not IShellLinkW link || instance is not IPersistFile persistFile)
                {
                    return false;
                }

                link.SetPath(_targetPath);
                link.SetDescription(_description ?? string.Empty);
                if (!string.IsNullOrWhiteSpace(_arguments))
                {
                    link.SetArguments(_arguments);
                }

                // SW_SHOWNORMAL
                link.SetShowCmd(1);

                persistFile.Save(shortcutPath, fRemember: true);
                return File.Exists(shortcutPath);
            }
            finally
            {
                if (Marshal.IsComObject(instance))
                {
                    Marshal.FinalReleaseComObject(instance);
                }
            }
        }
        catch (Exception ex) when (ex is COMException or InvalidCastException or UnauthorizedAccessException or IOException)
        {
            return false;
        }
    }
}