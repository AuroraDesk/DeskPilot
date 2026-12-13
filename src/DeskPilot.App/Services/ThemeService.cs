using System.Windows;
using System.Windows.Media;
using DeskPilot.Core.Configuration;

namespace DeskPilot.App.Services;

/// <summary>
/// Owns the window colour scheme. Named brushes are replaced in the resources of every
/// window that asks for it, so a theme switch needs no restart.
/// </summary>
public sealed class ThemeService
{
    /// <summary>Brush keys shared by all windows.</summary>
    public const string BackgroundKey = "BackgroundBrush";
    public const string SurfaceKey = "SurfaceBrush";
    public const string BorderKey = "BorderBrush";
    public const string TextKey = "TextBrush";
    public const string MutedKey = "MutedBrush";
    public const string AccentKey = "AccentBrush";
    public const string HighlightKey = "HighlightBrush";

    private static readonly SolidColorBrush DarkMatch = Create(Color.FromRgb(0xFB, 0xBF, 0x24));
    private static readonly SolidColorBrush LightMatch = Create(Color.FromRgb(0xB4, 0x53, 0x09));
    private static readonly SolidColorBrush DarkNormal = Create(Color.FromRgb(0xE2, 0xE8, 0xF0));
    private static readonly SolidColorBrush LightNormal = Create(Color.FromRgb(0x0F, 0x17, 0x2A));

    private static readonly (string Key, Color Dark, Color Light)[] Entries =
    [
        (BackgroundKey, Color.FromRgb(0x1E, 0x29, 0x3B), Color.FromRgb(0xF8, 0xFA, 0xFC)),
        (SurfaceKey,    Color.FromRgb(0x0F, 0x17, 0x2A), Color.FromRgb(0xFF, 0xFF, 0xFF)),
        (BorderKey,     Color.FromRgb(0x33, 0x41, 0x55), Color.FromRgb(0xCB, 0xD5, 0xE1)),
        (TextKey,       Color.FromRgb(0xE2, 0xE8, 0xF0), Color.FromRgb(0x0F, 0x17, 0x2A)),
        (MutedKey,      Color.FromRgb(0x94, 0xA3, 0xB8), Color.FromRgb(0x64, 0x74, 0x8B)),
        (AccentKey,     Color.FromRgb(0x25, 0x63, 0xEB), Color.FromRgb(0x25, 0x63, 0xEB)),
        (HighlightKey,  Color.FromRgb(0xFB, 0xBF, 0x24), Color.FromRgb(0xB4, 0x53, 0x09))
    ];

    /// <summary>Brush used for the matched part of a search result.</summary>
    public static SolidColorBrush MatchBrush { get; private set; } = DarkMatch;

    /// <summary>Brush used for the unmatched part of a search result.</summary>
    public static SolidColorBrush NormalBrush { get; private set; } = DarkNormal;

    private AppTheme _current;

    public ThemeService(AppTheme theme)
    {
        _current = theme;
        ApplyStaticBrushes();
    }

    public AppTheme Current => _current;

    /// <summary>Raised after the theme changed.</summary>
    public event EventHandler<AppTheme>? Changed;

    /// <summary>Switches the theme and notifies the subscribers.</summary>
    public void Set(AppTheme theme)
    {
        if (_current == theme)
        {
            return;
        }

        _current = theme;
        ApplyStaticBrushes();
        Changed?.Invoke(this, theme);
    }

    private void ApplyStaticBrushes()
    {
        var dark = _current == AppTheme.Dark;
        MatchBrush = dark ? DarkMatch : LightMatch;
        NormalBrush = dark ? DarkNormal : LightNormal;
    }

    /// <summary>
    /// Writes the current colours into the resources of <paramref name="window"/>. Missing
    /// keys are simply skipped, so a window may use only a subset of the palette.
    /// </summary>
    public void Apply(Window window)
    {
        ArgumentNullException.ThrowIfNull(window);

        foreach (var entry in Entries)
        {
            if (window.Resources.Contains(entry.Key))
            {
                window.Resources[entry.Key] = Create(entry.Dark, entry.Light);
            }
        }
    }

    private Color Pick(Color dark, Color light) => _current == AppTheme.Dark ? dark : light;

    private SolidColorBrush Create(Color dark, Color light)
    {
        var brush = new SolidColorBrush(Pick(dark, light));
        brush.Freeze();
        return brush;
    }

    private static SolidColorBrush Create(Color color)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        return brush;
    }
}
