using System.Windows;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using DeskPilot.Shell.Customization;

namespace DeskPilot.App.ViewModels;

/// <summary>
/// Drives the system customization window: the Windows light/dark theme, a read-only system
/// snapshot and a safe cleanup of disposable temp files. All effects are reversible and stay
/// inside the current user's scope, so the screen never needs elevated rights.
/// </summary>
public partial class SystemViewModel : ObservableObject
{
    private readonly SystemThemeService _theme;
    private readonly SystemInfoService _info;
    private readonly SystemCleanupService _cleanup;

    // Kept as a plain field because IsLight/IsDark are exposed as manual properties below.
    private bool _isLight;

    [ObservableProperty]
    private string _windowsVersion = string.Empty;

    [ObservableProperty]
    private string _registeredOwner = string.Empty;

    [ObservableProperty]
    private string _memoryText = string.Empty;

    [ObservableProperty]
    private string _diskText = string.Empty;

    [ObservableProperty]
    private string _statusText = string.Empty;

    [ObservableProperty]
    private bool _isBusy;

    public SystemViewModel(
        SystemThemeService theme,
        SystemInfoService info,
        SystemCleanupService cleanup)
    {
        _theme = theme;
        _info = info;
        _cleanup = cleanup;

        _isLight = _theme.IsCurrentlyLight();
        LoadInfo();
    }

    /// <summary>Mirrors the Windows light/dark switch. Applied immediately, like the app theme.</summary>
    public bool IsLight
    {
        get => _isLight;
        set
        {
            if (_isLight == value)
            {
                return;
            }

            _isLight = value;
            OnPropertyChanged();
            OnPropertyChanged(nameof(IsDark));

            if (_theme.SetLightTheme(value))
            {
                StatusText = value ? "Windows переключен на светлую тему." : "Windows переключен на тёмную тему.";
            }
            else
            {
                _isLight = !value;
                OnPropertyChanged();
                OnPropertyChanged(nameof(IsDark));
                StatusText = "Не удалось переключить тему Windows.";
            }
        }
    }

    /// <summary>Inverse of <see cref="IsLight"/>, bound to the dark radio button.</summary>
    public bool IsDark
    {
        get => !_isLight;
        set
        {
            if (value)
            {
                IsLight = false;
            }
        }
    }

    [RelayCommand]
    private void LoadInfo()
    {
        var info = _info.Gather();

        WindowsVersion = info.WindowsVersion;
        RegisteredOwner = info.RegisteredOwner;
        MemoryText = info.TotalMemoryMiB <= 0
            ? "не определена"
            : $"{info.TotalMemoryMiB / 1024.0:0.#} ГБ";
        DiskText = info.SystemDriveTotalGiB <= 0
            ? "не определён"
            : $"{info.SystemDriveFreeGiB:0.#} ГБ свободно из {info.SystemDriveTotalGiB:0.#} ГБ";
    }

    /// <summary>
    /// Runs the cleanup behind a confirmation: deleting user temp files is reversible in the
    /// sense that nothing permanent is removed, but it still touches the disk, so the user is
    /// asked first.
    /// </summary>
    [RelayCommand]
    private void Cleanup()
    {
        if (MessageBox.Show(
                "Удалить временные файлы текущего пользователя? Файлы, которые используют запущенные программы, будут пропущены.",
                "Очистка временных файлов",
                MessageBoxButton.YesNo,
                MessageBoxImage.Question) != MessageBoxResult.Yes)
        {
            return;
        }

        IsBusy = true;
        try
        {
            var result = _cleanup.CleanTempFolders();
            StatusText = result.DeletedFiles == 0
                ? "Временных файлов для удаления не нашлось."
                : $"Удалено объектов: {result.DeletedFiles}, освобождено: {result.FreedBytes / (1024.0 * 1024):0.#} МБ.";
        }
        finally
        {
            IsBusy = false;
        }
    }
}