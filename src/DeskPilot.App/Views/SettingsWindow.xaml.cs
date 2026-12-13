using System.Windows;
using DeskPilot.App.Services;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// Settings screen. The view model applies changes immediately; this class only wires the
/// theme so a switch repaints the window it is displayed in.
/// </summary>
public partial class SettingsWindow : Window
{
    private readonly ThemeService _theme;

    public SettingsWindow(SettingsViewModel viewModel, ThemeService theme)
    {
        InitializeComponent();

        _theme = theme;
        DataContext = viewModel;
        Icon = AppIcons.CreateWindowIcon();

        _theme.Apply(this);
        _theme.Changed += OnThemeChanged;
        Closed += (_, _) => _theme.Changed -= OnThemeChanged;
    }

    private void OnThemeChanged(object? sender, Core.Configuration.AppTheme theme)
        => Dispatcher.BeginInvoke(() => _theme.Apply(this));
}
