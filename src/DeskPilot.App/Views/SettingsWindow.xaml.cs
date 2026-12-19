using System.Windows;
using System.Windows.Controls;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// Settings tab content. The view model applies changes immediately; theming is owned by the
/// main window, so this control only wires the data context.
/// </summary>
public partial class SettingsWindow : UserControl
{
    public SettingsWindow(SettingsViewModel viewModel)
    {
        InitializeComponent();
        DataContext = viewModel;
    }
}