using System.Windows;
using DeskPilot.App.Services;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// Journal screen. The view model owns the list, the filters and the rollback; this class only
/// wires the view model and the theme.
/// </summary>
public partial class JournalWindow : Window
{
    private readonly ThemeService _theme;

    public JournalWindow(JournalViewModel viewModel, ThemeService theme)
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
