using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using DeskPilot.App.ViewModels;

namespace DeskPilot.App.Views;

/// <summary>
/// Search tab content in the main window. Reuses <see cref="PaletteViewModel"/> so the same
/// query, results and ranking are shown both in the hotkey overlay and here, but the tab stays
/// open after a launch and reacts to a double click.
/// </summary>
public partial class SearchView : UserControl
{
    private readonly PaletteViewModel _viewModel;

    public SearchView(PaletteViewModel viewModel)
    {
        InitializeComponent();
        _viewModel = viewModel;
        DataContext = viewModel;
    }

    /// <summary>Double click activates the selected result, same as Enter in the palette.</summary>
    private void OnResultDoubleClick(object sender, MouseButtonEventArgs e)
    {
        if (_viewModel.SelectedIndex >= 0 && _viewModel.SelectedIndex < _viewModel.Results.Count)
        {
            _viewModel.ActivateCommand.Execute(null);
        }
    }
}