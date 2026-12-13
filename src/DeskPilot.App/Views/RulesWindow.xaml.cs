using System.Windows;

namespace DeskPilot.App.Views;

public partial class RulesWindow : Window
{
    public RulesWindow()
    {
        InitializeComponent();
        Icon = Services.AppIcons.CreateWindowIcon();
    }
}
