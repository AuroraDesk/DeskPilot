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
using DeskPilot.Rules;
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

        var startup = StartupArgumentParser.Parse(e.Args, out var cliTerminated);
        if (cliTerminated)
        {
            // --help / --version / parse error: System.CommandLine already wrote its output
            // and set the exit code; shut down without starting the host or the tray.
            Shutdown();
            return;
        }

        // --- Single instance: a second launch asks the running one to reopen the palette ---
        using var singleInstance = new SingleInstanceGuard();
        if (!singleInstance.IsPrimaryInstance)
        {
            // Forward what this launch wanted to the running instance, then exit.
            var forwardable = startup.Command ?? (startup.CopyPath is { } path
                ? AppCommand.CopyPath(path)
                : AppCommand.OpenPalette);
            singleInstance.ForwardCommand(forwardable);
            Shutdown();
            return;
        }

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

        // --- Core services ---
        builder.Services.AddSingleton<ThemeService>(sp =>
            new ThemeService(sp.GetRequiredService<AppSettingsService>().Current.Theme));
        builder.Services.AddSingleton<Core.Security.PathGuard>();

        // --- Data ---
        builder.Services.AddSingleton(_ => new Database(Path.Combine(paths.DataDirectory, Database.FileName)));
        builder.Services.AddSingleton<DatabaseBackup>();
        builder.Services.AddSingleton<DatabaseMigrator>();
        builder.Services.AddSingleton<DatabaseReset>();
        builder.Services.AddSingleton<ItemsRepository>();
        builder.Services.AddSingleton<SettingsRepository>();
        builder.Services.AddSingleton<RootsRepository>();
        builder.Services.AddSingleton<RulesRepository>();
        builder.Services.AddSingleton<JournalRepository>();

        // --- Preferences ---
        builder.Services.AddSingleton<AppSettingsService>();
        builder.Services.AddSingleton<IRootsProvider, RootsProvider>();

        // --- Shell ---
        builder.Services.AddSingleton<IShortcutResolver, ShellLinkResolver>();
        builder.Services.AddSingleton<IProcessLauncher, ProcessLauncher>();
        builder.Services.AddSingleton<HotkeyService>();
        builder.Services.AddSingleton<HotkeyController>();
        builder.Services.AddSingleton<Shell.AutoStartService>();
        builder.Services.AddSingleton<Shell.Integration.ShellIntegrationService>();

        // --- Command handling (CLI flags, deskpilot:// URLs, second instance) ---
        builder.Services.AddSingleton<AppCommandHandler>();

        // --- System customization ---
        builder.Services.AddSingleton<Shell.Customization.SystemThemeService>();
        builder.Services.AddSingleton<Shell.Customization.SystemInfoService>();
        builder.Services.AddSingleton<Shell.Customization.SystemCleanupService>();

        // --- Search ---
        builder.Services.AddSingleton<AppsSearchProvider>();
        builder.Services.AddSingleton<ISearchProvider>(sp => sp.GetRequiredService<AppsSearchProvider>());
        builder.Services.AddSingleton<FilesSearchProvider>();
        builder.Services.AddSingleton<ISearchProvider>(sp => sp.GetRequiredService<FilesSearchProvider>());
        builder.Services.AddSingleton<Shell.Search.WindowsSearchProvider>();
        builder.Services.AddSingleton<ISearchProvider>(sp => sp.GetRequiredService<Shell.Search.WindowsSearchProvider>());
        builder.Services.AddSingleton<SearchService>();

        // --- Indexing ---
        builder.Services.AddSingleton<IStartMenuIndexer, StartMenuIndexer>();
        builder.Services.AddSingleton<IFolderIndexer>(sp => new FolderIndexer(
            sp.GetRequiredService<ItemsRepository>(),
            sp.GetRequiredService<IRootsProvider>(),
            sp.GetRequiredService<AppSettingsService>().Current.FileExtensions,
            sp.GetRequiredService<ILogger<FolderIndexer>>()));

        // --- Rules ---
        builder.Services.AddSingleton<RuleStore>();
        builder.Services.AddSingleton<RulePlanner>();
        builder.Services.AddSingleton<RuleExecutor>();
        builder.Services.AddSingleton<RuleRunner>();
        builder.Services.AddSingleton<UndoService>();

        // --- UI ---
        builder.Services.AddSingleton<ITrayCommands, WindowService>();
        builder.Services.AddSingleton<FileIconProvider>();
        builder.Services.AddSingleton(_ => AppIcons.CreateTrayIcon());
        builder.Services.AddSingleton<TrayIconService>();
        builder.Services.AddSingleton<PaletteViewModel>();
        builder.Services.AddSingleton<PaletteWindow>();
        builder.Services.AddSingleton<SettingsViewModel>();
        builder.Services.AddSingleton<RulesViewModel>();
        builder.Services.AddSingleton<JournalViewModel>();
        builder.Services.AddSingleton<SystemViewModel>();
        builder.Services.AddSingleton<ScheduleViewModel>();
        builder.Services.AddSingleton<MainWindow>();
        builder.Services.AddHostedService<IndexHostedService>();
        builder.Services.AddHostedService<ScheduledRunService>();
        builder.Services.AddHostedService<BackupHostedService>();

        _host = builder.Build();

        var lifetime = _host.Services.GetRequiredService<IHostApplicationLifetime>();
        lifetime.ApplicationStopping.Register(() => Dispatcher.BeginInvoke(() => Shutdown()));

        // --- Migrate before anything touches the database ---
        var migrator = _host.Services.GetRequiredService<DatabaseMigrator>();
        var logger = _host.Services.GetRequiredService<ILogger<App>>();
        var db = _host.Services.GetRequiredService<Database>();
        var schemaVersion = migrator.Migrate(db);

        // --- --reset: wipe settings and the index before anything reads them ---
        if (startup.Reset)
        {
            _host.Services.GetRequiredService<DatabaseReset>().ResetSettingsAndIndex();
            logger.LogWarning("--reset applied: settings and the search index were cleared.");
        }

        // --- Tray and hotkeys, both created on the UI thread ---
        _ = _host.Services.GetRequiredService<TrayIconService>();
        _ = _host.Services.GetRequiredService<HotkeyService>();

        // Resolve the runner early so the executor's whitelist tracks the roots from the start.
        _ = _host.Services.GetRequiredService<RuleRunner>();

        var settingsService = _host.Services.GetRequiredService<AppSettingsService>();
        var themeService = _host.Services.GetRequiredService<ThemeService>();
        themeService.Set(settingsService.Current.Theme);

        var hotkeys = _host.Services.GetRequiredService<HotkeyController>();
        hotkeys.TryApply(settingsService.Current.Hotkey);

        settingsService.Changed += (_, changed) =>
        {
            themeService.Set(changed.Theme);
            hotkeys.TryApply(changed.Hotkey);
        };

        // A second launch asks the primary instance to show the palette or forwards a command.
        var commands = _host.Services.GetRequiredService<ITrayCommands>();
        var commandHandler = _host.Services.GetRequiredService<AppCommandHandler>();
        singleInstance.ActivateRequested += (_, _) => Dispatcher.BeginInvoke(commands.OpenPalette);
        singleInstance.CommandReceived += (_, command) =>
            Dispatcher.BeginInvoke(() => commandHandler.Handle(command));

        logger.LogInformation(
            "DeskPilot started. Mode: {Mode}. Data: {Data}. Schema v{Schema}.",
            paths.IsPortable ? "portable" : "installed",
            paths.DataDirectory,
            schemaVersion);

        _host.Start();

        // A command from the command line (deskpilot:// URL or --copy-path) is handled on the
        // UI thread like a forwarded one; the main window is only shown for a plain launch.
        if (startup.Command is { } initialCommand)
        {
            commandHandler.Handle(initialCommand);
            return;
        }

        if (startup.CopyPath is { } pathToCopy)
        {
            commandHandler.HandleAndExit(AppCommand.CopyPath(pathToCopy));
            return;
        }

        // Show the single main window on launch; the palette is still opened by the hotkey.
        _host.Services.GetRequiredService<MainWindow>().ShowTab(0);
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
