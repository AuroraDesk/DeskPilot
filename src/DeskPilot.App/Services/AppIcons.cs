using System.IO;
using System.Reflection;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace DeskPilot.App.Services;

/// <summary>
/// Loads the application icon from the embedded <c>Assets\DeskPilot.ico</c> resource.
/// </summary>
internal static class AppIcons
{
    private const string ResourceName = "DeskPilot.App.Assets.DeskPilot.ico";

    private static Stream OpenStream()
    {
        var assembly = Assembly.GetExecutingAssembly();
        var stream = assembly.GetManifestResourceStream(ResourceName)
                     ?? throw new InvalidOperationException($"Embedded resource '{ResourceName}' was not found.");
        return stream;
    }

    /// <summary>Icon for the tray (<see cref="System.Drawing.Icon"/>).</summary>
    public static System.Drawing.Icon CreateTrayIcon() => new(OpenStream());

    /// <summary>Icon for WPF windows (<see cref="ImageSource"/>).</summary>
    public static ImageSource CreateWindowIcon()
    {
        using var stream = OpenStream();
        return BitmapFrame.Create(stream);
    }
}
