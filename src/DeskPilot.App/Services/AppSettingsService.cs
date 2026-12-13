using DeskPilot.Core.Configuration;
using DeskPilot.Data.Repositories;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Services;

/// <summary>
/// Holds the current preferences and persists every change. Components subscribe to
/// <see cref="Changed"/> to apply new values without a restart.
/// </summary>
public sealed class AppSettingsService
{
    private readonly SettingsRepository _repository;
    private readonly ILogger<AppSettingsService>? _logger;
    private AppSettings _current;

    public AppSettingsService(SettingsRepository repository, ILogger<AppSettingsService>? logger = null)
    {
        ArgumentNullException.ThrowIfNull(repository);

        _repository = repository;
        _logger = logger;
        _current = _repository.Load();
    }

    /// <summary>The settings currently in effect.</summary>
    public AppSettings Current => _current;

    /// <summary>Raised after a successful save, with the new settings.</summary>
    public event EventHandler<AppSettings>? Changed;

    /// <summary>
    /// Replaces the settings, persists them and raises <see cref="Changed"/>. A failed save
    /// leaves the previous values in place.
    /// </summary>
    public AppSettings Save(AppSettings settings)
    {
        ArgumentNullException.ThrowIfNull(settings);

        _repository.Save(settings);
        _current = settings;

        _logger?.LogInformation(
            "Settings saved: hotkey={Hotkey}, theme={Theme}, extensions={Extensions}.",
            settings.Hotkey,
            settings.Theme,
            settings.FileExtensions.Count);

        Changed?.Invoke(this, settings);
        return _current;
    }

    /// <summary>Reloads from the database; used after an external change.</summary>
    public AppSettings Reload()
    {
        _current = _repository.Load();
        Changed?.Invoke(this, _current);
        return _current;
    }
}
