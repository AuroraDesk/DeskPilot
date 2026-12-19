using DeskPilot.App.Views;
using DeskPilot.Core.Services;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Implements <see cref="ITrayCommands"/>: opens the single main window (with the requested
/// tab selected) or the command palette, and shuts the app down. Everything except the palette
/// lives inside <see cref="MainWindow"/>.
/// </summary>
public sealed class WindowService : ITrayCommands
{
    private readonly IHostApplicationLifetime _lifetime;
    private readonly IServiceProvider _services;
    private readonly ILogger<WindowService>? _logger;

    private MainWindow? _main;
    private PaletteWindow? _palette;

    public WindowService(
        IHostApplicationLifetime lifetime,
        IServiceProvider services,
        ILogger<WindowService>? logger = null)
    {
        _lifetime = lifetime;
        _services = services;
        _logger = logger;
    }

    public void OpenPalette()
    {
        _palette ??= _services.GetRequiredService<PaletteWindow>();
        _palette.ShowPalette();
    }

    public void OpenSettings() => ShowMain(0);

    public void OpenRules() => ShowMain(1);

    public void OpenJournal() => ShowMain(2);

    public void OpenSystem() => ShowMain(3);

    public void Exit()
    {
        _logger?.LogInformation("Exit requested from the tray menu.");
        _lifetime.StopApplication();
    }

    private void ShowMain(int tab)
    {
        _main ??= _services.GetRequiredService<MainWindow>();
        _main.ShowTab(tab);
        _logger?.LogInformation("Main window opened, tab {Tab}.", tab);
    }
}