using System.Windows;
using DeskPilot.App.Logging;
using DeskPilot.App.Services;
using DeskPilot.Core.Configuration;
using DeskPilot.Core.Services;
using DeskPilot.Shell.Tray;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App;

/// <summary>
/// Application entry point. Builds the generic host, registers services and keeps the
/// process alive in the tray.
/// </summary>
public partial class App : Application
{
    private IHost? _host;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        var startup = StartupArgumentParser.Parse(e.Args);

        var paths = AppPaths.Resolve(startup);
        paths.EnsureCreated();

        var builder = Host.CreateApplicationBuilder(new HostApplicationBuilderSettings
        {
            // Keep configuration lookups next to the executable, not at the caller's cwd.
            ContentRootPath = paths.ApplicationDirectory
        });

        builder.Logging.ClearProviders();
        builder.Logging.AddProvider(new FileLoggerProvider(paths.LogFilePath));
        builder.Logging.AddDebug();
        builder.Logging.SetMinimumLevel(LogLevel.Debug);

        builder.Services.AddSingleton(paths);
        builder.Services.AddSingleton<ITrayCommands, WindowService>();
        builder.Services.AddSingleton(_ => AppIcons.CreateTrayIcon());
        builder.Services.AddSingleton<TrayIconService>();

        _host = builder.Build();

        var lifetime = _host.Services.GetRequiredService<IHostApplicationLifetime>();
        lifetime.ApplicationStopping.Register(() => Dispatcher.BeginInvoke(() => Shutdown()));

        // Creates the tray icon right away; the host disposes it on shutdown.
        _ = _host.Services.GetRequiredService<TrayIconService>();

        var logger = _host.Services.GetRequiredService<ILogger<App>>();
        logger.LogInformation(
            "DeskPilot started. Mode: {Mode}. Data: {Data}",
            paths.IsPortable ? "portable" : "installed",
            paths.DataDirectory);

        if (startup.Reset)
        {
            logger.LogWarning("--reset was requested, but reset is not implemented yet.");
        }

        _host.Start();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        _host?.Dispose();
        base.OnExit(e);
    }
}
