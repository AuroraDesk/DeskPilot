using System.Windows;
using System.Windows.Controls;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// Journal tab content. The view model owns the list, the filters and the rollback; theming is
/// owned by the main window.
/// </summary>
public partial class JournalWindow : UserControl
{
    public JournalWindow(JournalViewModel viewModel)
    {
        InitializeComponent();
        DataContext = viewModel;
    }
}