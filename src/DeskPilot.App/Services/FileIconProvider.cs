using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace DeskPilot.App.Services;

/// <summary>
/// Resolves the native file-icon for a path or extension using <c>SHGetFileInfo</c>. Icons are
/// cached by a small key (extension, or a sentinel for folders), so repeated searches do not
/// hammer the shell. Fallback is <c>null</c>, which the UI treats as "draw the default".
/// </summary>
public sealed class FileIconProvider
{
    private const uint ShgfiIcon = 0x000000100;
    private const uint ShgfiLargeIcon = 0x000000000;
    private const uint ShgfiUsFileAttributes = 0x000000010;
    private const uint FileAttributeNormal = 0x00000080;

    private readonly Dictionary<string, ImageSource?> _cache = new(StringComparer.OrdinalIgnoreCase);
    private readonly object _gate = new();

    /// <summary>Icon for a folder.</summary>
    public ImageSource? GetFolderIcon()
    {
        const string folderKey = "\u0001dir";
        lock (_gate)
        {
            if (!_cache.TryGetValue(folderKey, out var icon))
            {
                icon = Capture(Environment.SystemDirectory, attributes: FileAttributeNormal, isDirectory: true);
                _cache[folderKey] = icon;
            }

            return icon;
        }
    }

    /// <summary>Icon for a file, keyed by its extension so the cache stays small.</summary>
    public ImageSource? GetFileIcon(string path)
    {
        var ext = string.IsNullOrWhiteSpace(Path.GetExtension(path))
            ? "\u0001file"
            : Path.GetExtension(path);

        lock (_gate)
        {
            if (_cache.TryGetValue(ext, out var icon))
            {
                return icon;
            }

            icon = Capture(path, attributes: FileAttributeNormal, isDirectory: false);
            _cache[ext] = icon;
            return icon;
        }
    }

    private static BitmapSource? Capture(string path, uint attributes, bool isDirectory)
    {
        var info = new ShFileInfo();
        var flags = ShgfiIcon | ShgfiUsFileAttributes | ShgfiLargeIcon;

        var handle = SHGetFileInfo(path, attributes, ref info, (uint)Marshal.SizeOf(info), flags);
        if (handle == IntPtr.Zero || info.HIcon == IntPtr.Zero)
        {
            return null;
        }

        try
        {
            using var icon = System.Drawing.Icon.FromHandle(info.HIcon);
            var source = Imaging.CreateBitmapSourceFromHIcon(icon.Handle, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions());
            if (source is null)
            {
                return null;
            }

            source.Freeze();
            return source;
        }
        catch (Exception ex) when (ex is ArgumentException or System.ComponentModel.Win32Exception or System.IO.IOException)
        {
            return null;
        }
        finally
        {
            // The handle returned by SHGetFileInfo must be destroyed by the caller.
            if (info.HIcon != IntPtr.Zero)
            {
                DestroyIcon(info.HIcon);
            }
        }
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct ShFileInfo
    {
        public IntPtr HIcon;
        public int IIcon;
        public uint DwAttributes;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
        public string DisplayName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)]
        public string TypeName;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr SHGetFileInfo(
        string pszPath,
        uint dwFileAttributes,
        ref ShFileInfo psfi,
        uint cbFileInfo,
        uint uFlags);

    [DllImport("user32.dll")]
    private static extern bool DestroyIcon(IntPtr hIcon);
}