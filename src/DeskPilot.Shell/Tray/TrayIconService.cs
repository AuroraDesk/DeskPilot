using System.Drawing;
using System.Windows;
using System.Windows.Controls;
using DeskPilot.Core.Services;
using H.NotifyIcon;
using Microsoft.Extensions.Logging;

namespace DeskPilot.Shell.Tray;

/// <summary>
/// Owns the tray icon and its context menu. Created once per application run on the UI thread.
/// </summary>
public sealed class TrayIconService : IDisposable
{
    private readonly TaskbarIcon _taskbarIcon;
    private readonly ILogger<TrayIconService>? _logger;
    private bool _disposed;

    public TrayIconService(Icon icon, ITrayCommands commands, ILogger<TrayIconService>? logger = null)
    {
        ArgumentNullException.ThrowIfNull(icon);
        ArgumentNullException.ThrowIfNull(commands);

        _logger = logger;

        _taskbarIcon = new TaskbarIcon
        {
            Icon = icon,
            ToolTipText = "DeskPilot",
            ContextMenu = BuildContextMenu(commands)
        };

        _taskbarIcon.ForceCreate(true);

        _logger?.LogInformation("Tray icon created: {Created}", _taskbarIcon.IsCreated);
    }

    private static ContextMenu BuildContextMenu(ITrayCommands commands)
    {
        var menu = new ContextMenu();

        menu.Items.Add(CreateItem("Открыть палитру", (_, _) => commands.OpenPalette()));
        menu.Items.Add(new Separator());
        menu.Items.Add(CreateItem("Правила", (_, _) => commands.OpenRules()));
        menu.Items.Add(CreateItem("Журнал", (_, _) => commands.OpenJournal()));
        menu.Items.Add(CreateItem("Система", (_, _) => commands.OpenSystem()));
        menu.Items.Add(CreateItem("Настройки", (_, _) => commands.OpenSettings()));
        menu.Items.Add(new Separator());
        menu.Items.Add(CreateItem("Выход", (_, _) => commands.Exit()));

        return menu;
    }

    private static MenuItem CreateItem(string header, RoutedEventHandler onClick)
    {
        var item = new MenuItem { Header = header };
        item.Click += onClick;
        return item;
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        _taskbarIcon.Dispose();
        _logger?.LogInformation("Tray icon disposed.");
    }
}
