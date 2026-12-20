using System.Windows;
using System.Windows.Controls;
using DeskPilot.App.Services;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// The single main window: a tabbed host for all DeskPilot screens (settings, rules, journal,
/// system, schedule). The command palette remains a separate lightweight overlay opened by the
/// global hotkey; everything else lives here. The theme is applied once and shared by all tabs.
/// </summary>
public partial class MainWindow : Window
{
    private readonly ThemeService _theme;

    public MainWindow(
        SettingsViewModel settings,
        RulesViewModel rules,
        JournalViewModel journal,
        SystemViewModel system,
        ScheduleViewModel schedule,
        PaletteViewModel palette,
        ThemeService theme)
    {
        InitializeComponent();

        _theme = theme;
        Icon = AppIcons.CreateWindowIcon();
        _theme.Apply(this);

        Tabs.Items.Clear();
        Tabs.Items.Add(new TabItem { Header = "Поиск", Content = new SearchView(palette) });
        Tabs.Items.Add(new TabItem { Header = "Настройки", Content = new SettingsWindow(settings) });
        Tabs.Items.Add(new TabItem { Header = "Правила", Content = new RulesWindow(rules) });
        Tabs.Items.Add(new TabItem { Header = "Журнал", Content = new JournalWindow(journal) });
        Tabs.Items.Add(new TabItem { Header = "Система", Content = new SystemWindow(system) });
        Tabs.Items.Add(new TabItem { Header = "Расписание", Content = new ScheduleView(schedule) });

        _theme.Changed += OnThemeChanged;
        Closed += (_, _) => _theme.Changed -= OnThemeChanged;

        // List-backed tabs are refreshed whenever the window gains focus, so the data shown is
        // current after rules ran in the background or the journal changed.
        Activated += (_, _) =>
        {
            rules.ReloadCommand.Execute(null);
            journal.ReloadCommand.Execute(null);
        };
    }

    private void OnThemeChanged(object? sender, Core.Configuration.AppTheme theme)
        => Dispatcher.BeginInvoke(() => _theme.Apply(this));

    /// <summary>
    /// Shows the window (focusing it) and selects the given tab by index:
    /// 0 — Поиск, 1 — Настройки, 2 — Правила, 3 — Журнал, 4 — Система, 5 — Расписание.
    /// </summary>
    public void ShowTab(int index)
    {
        if (!IsVisible)
        {
            Show();
        }

        if (WindowState == WindowState.Minimized)
        {
            WindowState = WindowState.Normal;
        }

        Activate();
        Focus();

        if (index >= 0 && index < Tabs.Items.Count)
        {
            Tabs.SelectedIndex = index;
        }
    }
}