using System.Windows;
using System.Windows.Controls;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// Rules tab content. The view model owns the list, the preview and import/export; theming is
/// owned by the main window.
/// </summary>
public partial class RulesWindow : UserControl
{
    public RulesWindow(RulesViewModel viewModel)
    {
        InitializeComponent();
        DataContext = viewModel;
    }
}