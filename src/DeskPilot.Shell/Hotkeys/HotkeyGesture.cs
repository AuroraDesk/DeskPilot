using System.Globalization;
using System.Windows.Input;

namespace DeskPilot.Shell.Hotkeys;

/// <summary>
/// A parsed global hotkey such as <c>Ctrl+Space</c>. Modifiers use the Win32
/// <c>MOD_*</c> values so the gesture can be passed to <c>RegisterHotKey</c> directly.
/// </summary>
public sealed record HotkeyGesture(uint Modifiers, uint VirtualKey)
{
    public const uint ModAlt = 0x0001;
    public const uint ModControl = 0x0002;
    public const uint ModShift = 0x0004;
    public const uint ModWin = 0x0008;
    public const uint ModNoRepeat = 0x4000;

    /// <summary>Default palette hotkey: <c>Ctrl+Space</c>.</summary>
    public static HotkeyGesture Default { get; } = new(ModControl, 0x20);

    /// <summary>Fallback used when the default is already taken by another application.</summary>
    public static HotkeyGesture Fallback { get; } = new(ModAlt, 0x20);

    /// <summary>
    /// Parses strings like <c>Ctrl+Space</c>, <c>Alt+Shift+P</c> or <c>Win+`</c>.
    /// </summary>
    public static bool TryParse(string? text, out HotkeyGesture? gesture)
    {
        gesture = null;

        if (string.IsNullOrWhiteSpace(text))
        {
            return false;
        }

        var parts = text.Split('+', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        if (parts.Length < 2)
        {
            return false;
        }

        uint modifiers = 0;
        Key? key = null;

        foreach (var part in parts)
        {
            switch (part.ToLowerInvariant())
            {
                case "ctrl":
                case "control":
                    modifiers |= ModControl;
                    break;
                case "alt":
                    modifiers |= ModAlt;
                    break;
                case "shift":
                    modifiers |= ModShift;
                    break;
                case "win":
                case "windows":
                    modifiers |= ModWin;
                    break;
                default:
                    if (key is not null)
                    {
                        // Two non-modifier keys: not a valid gesture.
                        return false;
                    }

                    if (!Enum.TryParse<Key>(part, ignoreCase: true, out var parsed) || parsed == Key.None)
                    {
                        return false;
                    }

                    key = parsed;
                    break;
            }
        }

        if (key is null || modifiers == 0)
        {
            return false;
        }

        var virtualKey = (uint)KeyInterop.VirtualKeyFromKey(key.Value);
        if (virtualKey == 0)
        {
            return false;
        }

        gesture = new HotkeyGesture(modifiers, virtualKey);
        return true;
    }

    /// <summary>Human readable form, e.g. <c>Ctrl+Space</c>.</summary>
    public string ToDisplayString()
    {
        var parts = new List<string>(4);

        if ((Modifiers & ModControl) != 0)
        {
            parts.Add("Ctrl");
        }

        if ((Modifiers & ModAlt) != 0)
        {
            parts.Add("Alt");
        }

        if ((Modifiers & ModShift) != 0)
        {
            parts.Add("Shift");
        }

        if ((Modifiers & ModWin) != 0)
        {
            parts.Add("Win");
        }

        var key = KeyInterop.KeyFromVirtualKey((int)VirtualKey);
        parts.Add(key.ToString());

        return string.Join('+', parts);
    }

    public override string ToString() => ToDisplayString();

    /// <summary>Formats the gesture for logging without depending on the current UI culture.</summary>
    public string ToInvariantString() => string.Format(
        CultureInfo.InvariantCulture,
        "mods=0x{0:X} vk=0x{1:X}",
        Modifiers,
        VirtualKey);
}
