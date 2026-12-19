using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using DeskPilot.App.Services;

namespace DeskPilot.App.ViewModels;

/// <summary>
/// Drives the "Расписание" tab: the intervals for the automatic rules run and the database
/// backup. Saved immediately through <see cref="AppSettingsService"/>; the hosted services pick
/// the new values up on their next tick, so no restart is needed.
/// </summary>
public partial class ScheduleViewModel : ObservableObject
{
    private readonly AppSettingsService _settings;

    [ObservableProperty]
    private string _ruleIntervalText = string.Empty;

    [ObservableProperty]
    private string _backupIntervalText = string.Empty;

    [ObservableProperty]
    private string _statusText = string.Empty;

    public ScheduleViewModel(AppSettingsService settings)
    {
        _settings = settings;
        _ruleIntervalText = settings.Current.RuleIntervalHours.ToString(System.Globalization.CultureInfo.InvariantCulture);
        _backupIntervalText = settings.Current.BackupIntervalDays.ToString(System.Globalization.CultureInfo.InvariantCulture);
    }

    [RelayCommand]
    private void Save()
    {
        if (!int.TryParse(RuleIntervalText, out var hours) || hours < 1 || hours > 8760)
        {
            StatusText = "Интервал правил — целое число часов (минимум 1).";
            return;
        }

        if (!int.TryParse(BackupIntervalText, out var days) || days < 1 || days > 365)
        {
            StatusText = "Интервал резервной копии — целое число дней (минимум 1).";
            return;
        }

        _settings.Save(_settings.Current with
        {
            RuleIntervalHours = hours,
            BackupIntervalDays = days
        });

        RuleIntervalText = hours.ToString(System.Globalization.CultureInfo.InvariantCulture);
        BackupIntervalText = days.ToString(System.Globalization.CultureInfo.InvariantCulture);

        StatusText = $"Сохранено: правила — каждые {hours} ч, бэкап — каждые {days} дн. Применено без перезапуска.";
    }
}