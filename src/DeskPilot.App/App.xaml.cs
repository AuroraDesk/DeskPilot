using System.IO;
using System.Windows;
using System.Windows.Threading;
using DeskPilot.App.Logging;
using DeskPilot.App.Services;
using DeskPilot.App.ViewModels;
using DeskPilot.App.Views;
using DeskPilot.Core.Configuration;
using DeskPilot.Core.Search;
using DeskPilot.Core.Services;
using DeskPilot.Data;
using DeskPilot.Data.Repositories;
using DeskPilot.Indexing;
using DeskPilot.Search;
using DeskPilot.Search.Providers;
using DeskPilot.Shell;
using DeskPilot.Shell.Hotkeys;
using DeskPilot.Shell.Shortcuts;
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

        DispatcherUnhandledException += OnUnhandledException;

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

        // --- Data ---
        builder.Services.AddSingleton(_ => new Database(Path.Combine(paths.DataDirectory, Database.FileName)));
        builder.Services.AddSingleton<DatabaseMigrator>();
        builder.Services.AddSingleton<ItemsRepository>();

        // --- Shell ---
        builder.Services.AddSingleton<IShortcutResolver, ShellLinkResolver>();
        builder.Services.AddSingleton<IProcessLauncher, ProcessLauncher>();
        builder.Services.AddSingleton<HotkeyService>();
        builder.Services.AddSingleton<HotkeyController>();

        // --- Search ---
        builder.Services.AddSingleton<AppsSearchProvider>();
        builder.Services.AddSingleton<ISearchProvider>(sp => sp.GetRequiredService<AppsSearchProvider>());
        builder.Services.AddSingleton<SearchService>();

        // --- Indexing ---
        builder.Services.AddSingleton<IStartMenuIndexer, StartMenuIndexer>();

        // --- UI ---
        builder.Services.AddSingleton<ITrayCommands, WindowService>();
        builder.Services.AddSingleton(_ => AppIcons.CreateTrayIcon());
        builder.Services.AddSingleton<TrayIconService>();
        builder.Services.AddSingleton<PaletteViewModel>();
        builder.Services.AddSingleton<PaletteWindow>();
        builder.Services.AddHostedService<StartupIndexService>();

        _host = builder.Build();

        var lifetime = _host.Services.GetRequiredService<IHostApplicationLifetime>();
        lifetime.ApplicationStopping.Register(() => Dispatcher.BeginInvoke(() => Shutdown()));

        // --- Migrate before anything touches the database ---
        var migrator = _host.Services.GetRequiredService<DatabaseMigrator>();
        var logger = _host.Services.GetRequiredService<ILogger<App>>();
        var schemaVersion = migrator.Migrate(_host.Services.GetRequiredService<Database>());

        // --- Tray and hotkeys, both created on the UI thread ---
        _ = _host.Services.GetRequiredService<TrayIconService>();
        _ = _host.Services.GetRequiredService<HotkeyService>();
        _ = _host.Services.GetRequiredService<HotkeyController>();

        logger.LogInformation(
            "DeskPilot started. Mode: {Mode}. Data: {Data}. Schema v{Schema}.",
            paths.IsPortable ? "portable" : "installed",
            paths.DataDirectory,
            schemaVersion);

        if (startup.Reset)
        {
            logger.LogWarning("--reset was requested, but reset is not implemented yet.");
        }

        _host.Start();
    }

    private void OnUnhandledException(object sender, DispatcherUnhandledExceptionEventArgs e)
    {
        var logger = _host?.Services.GetRequiredService<ILogger<App>>();
        logger?.LogError(e.Exception, "Unhandled exception.");

        // Keep the application alive; a crash in the palette must not kill the tray.
        e.Handled = true;
    }

    protected override void OnExit(ExitEventArgs e)
    {
        _host?.Dispose();
        base.OnExit(e);
    }
}
