using System.Windows;
using DeskPilot.Core.Configuration;

namespace DeskPilot.App.Views;

public partial class SettingsWindow : Window
{
    public SettingsWindow()
    {
        InitializeComponent();
        Icon = Services.AppIcons.CreateWindowIcon();
    }
}
