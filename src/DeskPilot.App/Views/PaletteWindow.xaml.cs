using System.Windows;

namespace DeskPilot.App.Views;

public partial class PaletteWindow : Window
{
    public PaletteWindow()
    {
        InitializeComponent();
        Icon = Services.AppIcons.CreateWindowIcon();
    }
}
