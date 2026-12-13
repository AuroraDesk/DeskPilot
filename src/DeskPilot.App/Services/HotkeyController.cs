using DeskPilot.Core.Services;
using DeskPilot.Shell.Hotkeys;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Bridges the global hotkey to the tray commands. Registers the configured gesture and
/// falls back to the alternative one when the configured gesture is already taken.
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
    }

    /// <summary>The gesture that is actually registered, or null when none is available.</summary>
    public HotkeyGesture? ActiveGesture { get; private set; }

    /// <summary>
    /// Registers the configured gesture, falling back to <see cref="HotkeyGesture.Fallback"/>.
    /// Returns true when something is registered.
    /// </summary>
    public bool TryApply(string? configuredGesture)
    {
        HotkeyGesture wanted = HotkeyGesture.Default;

        if (!string.IsNullOrWhiteSpace(configuredGesture))
        {
            if (HotkeyGesture.TryParse(configuredGesture, out var parsed) && parsed is not null)
            {
                wanted = parsed;
            }
            else
            {
                _logger?.LogWarning(
                    "Configured hotkey '{Configured}' is not usable; using {Default}.",
                    configuredGesture,
                    wanted.ToDisplayString());
            }
        }

        if (_hotkeys.TryRegisterWithFallback(wanted, out var registered, out var usedFallback))
        {
            ActiveGesture = registered;

            if (usedFallback)
            {
                _logger?.LogWarning(
                    "The configured hotkey {Wanted} is busy; using {Fallback} instead.",
                    wanted.ToDisplayString(),
                    registered.ToDisplayString());
            }

            return true;
        }

        _logger?.LogError(
            "Neither {Wanted} nor {Fallback} could be registered. " +
            "The palette can still be opened from the tray icon.",
            wanted.ToDisplayString(),
            HotkeyGesture.Fallback.ToDisplayString());

        return false;
    }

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
