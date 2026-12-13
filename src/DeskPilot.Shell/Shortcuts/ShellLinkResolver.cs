using System.IO;
using System.Runtime.InteropServices;
using System.Runtime.Versioning;
using System.Text;
using DeskPilot.Core.Services;
using Microsoft.Extensions.Logging;

namespace DeskPilot.Shell.Shortcuts;

/// <summary>
/// Reads the target of a <c>.lnk</c> file through the Shell COM interface
/// (<c>IShellLinkW</c> + <c>IPersistFile</c>).
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class ShellLinkResolver : IShortcutResolver
{
    private static readonly Guid ShellLinkClsid = new("00021401-0000-0000-C000-000000000046");

    private readonly ILogger<ShellLinkResolver>? _logger;

    public ShellLinkResolver(ILogger<ShellLinkResolver>? logger = null)
    {
        _logger = logger;
    }

    public ShortcutTarget? Resolve(string shortcutPath)
    {
        if (string.IsNullOrWhiteSpace(shortcutPath) || !File.Exists(shortcutPath))
        {
            return null;
        }

        var type = Type.GetTypeFromCLSID(ShellLinkClsid)
                   ?? throw new InvalidOperationException("ShellLink COM class is unavailable.");

        object instance;
        try
        {
            instance = Activator.CreateInstance(type)
                       ?? throw new InvalidOperationException("Activator.CreateInstance returned null.");
        }
        catch (Exception ex) when (ex is COMException or InvalidCastException)
        {
            _logger?.LogDebug(ex, "Could not create the ShellLink COM object.");
            return null;
        }

        try
        {
            if (instance is not IPersistFile persistFile)
            {
                return null;
            }

            // STGM_READ
            persistFile.Load(shortcutPath, 0);

            if (instance is not IShellLinkW link)
            {
                return null;
            }

            link.Resolve(IntPtr.Zero, 0);

            var pathBuffer = new StringBuilder(512);
            var workingDirectory = new StringBuilder(512);
            var arguments = new StringBuilder(512);

            // SLGP_UNCPRIORITY: prefer a UNC path when the target is available.
            link.GetPath(pathBuffer, pathBuffer.Capacity, nint.Zero, 0x2);
            link.GetWorkingDirectory(workingDirectory, workingDirectory.Capacity);
            link.GetArguments(arguments, arguments.Capacity);

            var target = pathBuffer.ToString();
            if (string.IsNullOrWhiteSpace(target) || !File.Exists(target))
            {
                return null;
            }

            return new ShortcutTarget
            {
                TargetPath = target,
                Arguments = EmptyToNull(arguments.ToString()),
                WorkingDirectory = EmptyToNull(workingDirectory.ToString())
            };
        }
        catch (COMException ex)
        {
            _logger?.LogDebug(ex, "Failed to resolve shortcut: {Path}", shortcutPath);
            return null;
        }
        finally
        {
            if (instance is IDisposable disposable)
            {
                disposable.Dispose();
            }

            if (Marshal.IsComObject(instance))
            {
                Marshal.FinalReleaseComObject(instance);
            }
        }
    }

    private static string? EmptyToNull(string? value) => string.IsNullOrWhiteSpace(value) ? null : value;
}
