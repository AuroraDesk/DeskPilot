using DeskPilot.Core.Services;
using DeskPilot.Shell.Hotkeys;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Bridges the global hotkey to the tray commands. Registers the default gesture and falls
/// back to the alternative one when the default is already taken.
/// </summary>
public sealed class HotkeyController : IDisposable
{
    private readonly HotkeyService _hotkeys;
    private readonly ITrayCommands _commands;
    private readonly ILogger<HotkeyController>? _logger;
    private bool _disposed;

    public HotkeyController(
        HotkeyService hotkeys,
        ITrayCommands commands,
        ILogger<HotkeyController>? logger = null)
    {
        _hotkeys = hotkeys;
        _commands = commands;
        _logger = logger;

        _hotkeys.Pressed += OnPressed;

        if (_hotkeys.TryRegisterWithFallback(out var registered, out var usedFallback))
        {
            ActiveGesture = registered;

            if (usedFallback)
            {
                _logger?.LogWarning(
                    "The default hotkey {Default} is busy; using {Fallback} instead. " +
                    "Change it in Settings.",
                    HotkeyGesture.Default.ToDisplayString(),
                    registered.ToDisplayString());
            }
        }
        else
        {
            _logger?.LogError(
                "Neither {Default} nor {Fallback} could be registered. " +
                "The palette can still be opened from the tray icon.",
                HotkeyGesture.Default.ToDisplayString(),
                HotkeyGesture.Fallback.ToDisplayString());
        }
    }

    /// <summary>The gesture that is actually registered, or null when none is available.</summary>
    public HotkeyGesture? ActiveGesture { get; }

    private void OnPressed(object? sender, EventArgs e)
    {
        _logger?.LogDebug("Hotkey pressed, opening the palette.");
        _commands.OpenPalette();
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        _hotkeys.Pressed -= OnPressed;
    }
}
