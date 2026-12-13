using System.Windows;
using DeskPilot.App.Views;
using DeskPilot.Core.Services;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Implements <see cref="ITrayCommands"/>: shows the windows on demand and shuts the app down.
/// Each window is created lazily and reused while it stays open.
/// </summary>
public sealed class WindowService : ITrayCommands
{
    private readonly Dictionary<Type, Window> _windows = [];
    private readonly IHostApplicationLifetime _lifetime;
    private readonly ILogger<WindowService>? _logger;

    public WindowService(IHostApplicationLifetime lifetime, ILogger<WindowService>? logger = null)
    {
        _lifetime = lifetime;
        _logger = logger;
    }

    public void OpenPalette() => Show<PaletteWindow>();

    public void OpenRules() => Show<RulesWindow>();

    public void OpenSettings() => Show<SettingsWindow>();

    public void Exit()
    {
        _logger?.LogInformation("Exit requested from the tray menu.");
        _lifetime.StopApplication();
    }

    private void Show<TWindow>()
        where TWindow : Window, new()
    {
        var key = typeof(TWindow);

        if (!_windows.TryGetValue(key, out var window))
        {
            window = new TWindow();
            window.Closed += (_, _) => _windows.Remove(key);
            _windows[key] = window;
        }

        Activate(window);

        _logger?.LogInformation("Window opened: {Title}", window.Title);
    }

    private static void Activate(Window window)
    {
        if (!window.IsVisible)
        {
            window.Show();
        }

        if (window.WindowState == WindowState.Minimized)
        {
            window.WindowState = WindowState.Normal;
        }

        window.Activate();
        window.Focus();
    }
}
