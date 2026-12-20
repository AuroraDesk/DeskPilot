using System.Collections.ObjectModel;
using System.IO;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using DeskPilot.App.Services;
using DeskPilot.Core.Configuration;
using DeskPilot.Core.Services;
using DeskPilot.Shell.Hotkeys;
using DeskPilot.Shell.Integration;
using Microsoft.Win32;

namespace DeskPilot.App.ViewModels;

/// <summary>
/// Drives the settings window: hotkey, theme, watched folders, autostart, Windows integration
/// and the portable flag. Changes take effect immediately, without restarting the application.
/// </summary>
public partial class SettingsViewModel : ObservableObject
{
    private readonly AppSettingsService _settings;
    private readonly IRootsProvider _roots;
    private readonly HotkeyController _hotkeys;
    private readonly ThemeService _theme;
    private readonly AppPaths _paths;
    private readonly Shell.AutoStartService _autoStart;
    private readonly ShellIntegrationService _shellIntegration;

    public SettingsViewModel(
        AppSettingsService settings,
        IRootsProvider roots,
        HotkeyController hotkeys,
        ThemeService theme,
        AppPaths paths,
        Shell.AutoStartService autoStart,
        ShellIntegrationService shellIntegration)
    {
        _settings = settings;
        _roots = roots;
        _hotkeys = hotkeys;
        _theme = theme;
        _paths = paths;
        _autoStart = autoStart;
        _shellIntegration = shellIntegration;

        var current = _settings.Current;
        _hotkeyText = current.Hotkey;
        _autoStartEnabled = _autoStart.IsEnabled();
        _shellIntegrationEnabled = _shellIntegration.IsInstalled;

        foreach (var root in _roots.Roots)
        {
            Roots.Add(root);
        }

        StatusText = DescribeActiveGesture();
    }

    /// <summary>Watched folders, in display order.</summary>
    public ObservableCollection<string> Roots { get; } = [];

    /// <summary>Profile folders that can be added with one click.</summary>
    public IReadOnlyList<string> QuickRoots { get; } = AppSettings.DefaultRoots;

    /// <summary>Data folder, shown so the user knows where the database lives.</summary>
    public string DataDirectory => _paths.DataDirectory;

    /// <summary>Human readable storage mode.</summary>
    public string ModeText => _paths.IsPortable ? "portable (данные рядом с .exe)" : "installed (%LocalAppData%)";

    [ObservableProperty]
    private string _hotkeyText;

    [ObservableProperty]
    private string _statusText;

    [ObservableProperty]
    private string _newRootPath = string.Empty;

    [ObservableProperty]
    private int _selectedRootIndex = -1;

    /// <summary>
    /// Mirrors the "запускать вместе с Windows" checkbox. The registry is written on every
    /// change, so the setting behaves like the theme: immediate, without a restart.
    /// </summary>
    public bool AutoStartEnabled
    {
        get => _autoStartEnabled;
        set
        {
            if (_autoStartEnabled == value)
            {
                return;
            }

            _autoStartEnabled = value;
            OnPropertyChanged();

            if (_autoStart.SetEnabled(value, _paths.IsPortable))
            {
                StatusText = value
                    ? "Автозапуск включён: DeskPilot будет стартовать с Windows."
                    : "Автозапуск выключен.";
            }
            else
            {
                _autoStartEnabled = !value;
                OnPropertyChanged();
                StatusText = "Не удалось изменить автозапуск (нет прав на запись в реестр).";
            }
        }
    }

    private bool _autoStartEnabled;

    /// <summary>
    /// Mirrors the "интеграция с Windows" checkbox. Installing writes the deskpilot:// URL
    /// protocol and the context menu entries under HKCU; uninstalling removes them (and the
    /// SendTo shortcut). No admin rights are needed.
    /// </summary>
    public bool ShellIntegrationEnabled
    {
        get => _shellIntegrationEnabled;
        set
        {
            if (_shellIntegrationEnabled == value)
            {
                return;
            }

            _shellIntegrationEnabled = value;
            OnPropertyChanged();

            bool ok;
            if (value)
            {
                ok = _shellIntegration.Install()
                     && _shellIntegration.CreateSendToShortcut() is not null;
            }
            else
            {
                _shellIntegration.Uninstall();
                _shellIntegration.RemoveSendToShortcut();
                ok = true;
            }

            if (ok)
            {
                StatusText = value
                    ? "Интеграция включена: контекстное меню, deskpilot:// и SendTo."
                    : "Интеграция выключена.";
            }
            else
            {
                _shellIntegrationEnabled = !value;
                OnPropertyChanged();
                StatusText = "Не удалось изменить интеграцию (нет прав на запись в реестр).";
            }
        }
    }

    private bool _shellIntegrationEnabled;

    /// <summary>Two-way mirror of the theme radio buttons.</summary>
    public bool IsDarkTheme
    {
        get => _theme.Current == AppTheme.Dark;
        set
        {
            if (value && _theme.Current != AppTheme.Dark)
            {
                _theme.Set(AppTheme.Dark);
                OnPropertyChanged();
                OnPropertyChanged(nameof(IsLightTheme));
                PersistTheme();
            }
        }
    }

    /// <summary>Two-way mirror of the theme radio buttons.</summary>
    public bool IsLightTheme
    {
        get => _theme.Current == AppTheme.Light;
        set
        {
            if (value && _theme.Current != AppTheme.Light)
            {
                _theme.Set(AppTheme.Light);
                OnPropertyChanged();
                OnPropertyChanged(nameof(IsDarkTheme));
                PersistTheme();
            }
        }
    }

    /// <summary>Applies the hotkey and persists the whole settings record.</summary>
    [RelayCommand]
    private void Save()
    {
        var trimmed = HotkeyText.Trim();

        if (!HotkeyGesture.TryParse(trimmed, out var parsed) || parsed is null)
        {
            StatusText = "Не удалось разобрать сочетание. Пример: Ctrl+Space.";
            return;
        }

        var normalized = parsed.ToDisplayString();
        _settings.Save(_settings.Current with { Hotkey = normalized });

        _hotkeys.TryApply(normalized);
        HotkeyText = normalized;
        StatusText = DescribeActiveGesture();
    }

    /// <summary>Adds the folder typed into the input field.</summary>
    [RelayCommand]
    private void AddRoot()
    {
        var typed = NewRootPath;
        if (string.IsNullOrWhiteSpace(typed))
        {
            StatusText = "Укажите путь к папке.";
            return;
        }

        Add(typed);
        NewRootPath = string.Empty;
    }

    /// <summary>Adds one of the well-known profile folders.</summary>
    [RelayCommand]
    private void AddQuickRoot(string? name)
    {
        if (string.IsNullOrWhiteSpace(name))
        {
            return;
        }

        var profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        Add(Path.Combine(profile, name));
    }

    /// <summary>Opens the native folder picker.</summary>
    [RelayCommand]
    private void BrowseRoot()
    {
        try
        {
            var dialog = new OpenFolderDialog { Title = "Выберите папку для индексации" };
            if (dialog.ShowDialog() == true)
            {
                Add(dialog.FolderName);
            }
        }
        catch (Exception ex)
        {
            StatusText = $"Не удалось открыть выбор папки: {ex.Message}";
        }
    }

    [RelayCommand]
    private void RemoveRoot()
    {
        if (SelectedRootIndex < 0 || SelectedRootIndex >= Roots.Count)
        {
            return;
        }

        var removed = Roots[SelectedRootIndex];
        Roots.RemoveAt(SelectedRootIndex);
        SelectedRootIndex = -1;

        PersistRoots();
        StatusText = $"Удалён корень: {removed}";
    }

    /// <summary>
    /// Creates or removes <c>portable.flag</c> next to the executable. Takes effect on the
    /// next start, which the status line states explicitly.
    /// </summary>
    [RelayCommand]
    private void TogglePortable()
    {
        var flag = Path.Combine(_paths.ApplicationDirectory, AppPaths.PortableFlagFileName);

        try
        {
            if (File.Exists(flag))
            {
                File.Delete(flag);
                StatusText = "Portable-флаг удалён. Перезапустите приложение: данные снова пойдут в %LocalAppData%\\DeskPilot.";
            }
            else
            {
                File.WriteAllText(flag, string.Empty);
                StatusText = "Portable-флаг создан. Перезапустите приложение: данные будут в .\\data рядом с .exe.";
            }

            OnPropertyChanged(nameof(ModeText));
        }
        catch (Exception ex)
        {
            StatusText = $"Не удалось изменить portable-флаг: {ex.Message}";
        }
    }

    private void Add(string path)
    {
        if (!Directory.Exists(path))
        {
            StatusText = $"Папка не найдена: {path}";
            return;
        }

        if (Roots.Contains(path, StringComparer.OrdinalIgnoreCase))
        {
            StatusText = "Эта папка уже в списке.";
            return;
        }

        Roots.Add(path);
        PersistRoots();
        StatusText = $"Добавлен корень: {path}";
    }

    private void PersistRoots()
    {
        // SetRoots resolves, filters out forbidden and missing folders, and returns exactly
        // what the indexer accepted; the list is mirrored back so the UI cannot drift.
        var accepted = _roots.SetRoots(Roots.ToList());

        Roots.Clear();
        foreach (var root in accepted)
        {
            Roots.Add(root);
        }

        SelectedRootIndex = -1;
    }

    private void PersistTheme()
    {
        _settings.Save(_settings.Current with { Theme = _theme.Current });
        StatusText = $"Тема: {(_theme.Current == AppTheme.Dark ? "тёмная" : "светлая")}";
    }

    private string DescribeActiveGesture() => _hotkeys.ActiveGesture is { } gesture
        ? $"Активная клавиша: {gesture.ToDisplayString()}"
        : "Клавиша не зарегистрирована";
}
