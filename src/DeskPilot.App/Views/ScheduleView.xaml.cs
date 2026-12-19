using System.Windows;
using System.Windows.Controls;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// Scheduling tab content. The view model persists the intervals; theming is owned by the main
/// window.
/// </summary>
public partial class ScheduleView : UserControl
{
    public ScheduleView(ScheduleViewModel viewModel)
    {
        InitializeComponent();
        DataContext = viewModel;
    }
}