using System.Windows;
using System.Windows.Controls;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// System customization tab content. The view model applies changes immediately; theming is
/// owned by the main window.
/// </summary>
public partial class SystemWindow : UserControl
{
    public SystemWindow(SystemViewModel viewModel)
    {
        InitializeComponent();
        DataContext = viewModel;
    }
}