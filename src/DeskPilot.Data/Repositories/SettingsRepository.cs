using Dapper;
using DeskPilot.Core.Configuration;

namespace DeskPilot.Data.Repositories;

/// <summary>
/// Reads and writes the <c>settings</c> table. Values are stored as plain strings under
/// well-known keys so that the database stays readable by hand.
/// </summary>
public sealed class SettingsRepository
{
    public const string HotkeyKey = "hotkey";
    public const string ThemeKey = "theme";
    public const string FileExtensionsKey = "file_extensions";
    public const string RuleIntervalKey = "rule_interval_hours";
    public const string BackupIntervalKey = "backup_interval_days";

    private readonly Database _database;

    public SettingsRepository(Database database)
    {
        ArgumentNullException.ThrowIfNull(database);
        _database = database;
    }

    public string? Get(string key)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(key);

        using var connection = _database.Open();
        return connection.QueryFirstOrDefault<string>(
            "SELECT value FROM settings WHERE key = @Key;",
            new { Key = key });
    }

    public void Set(string key, string? value)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(key);

        using var connection = _database.Open();
        connection.Execute(
            """
            INSERT INTO settings (key, value) VALUES (@Key, @Value)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value;
            """,
            new { Key = key, Value = value });
    }

    /// <summary>
    /// Loads the stored preferences, falling back to the defaults for every missing key.
    /// A malformed value never throws: the default is used and the caller is not told,
    /// because a broken preference must not prevent the application from starting.
    /// </summary>
    public AppSettings Load()
    {
        var defaults = AppSettings.Default;

        using var connection = _database.Open();
        var stored = connection.Query<(string Key, string? Value)>(
                "SELECT key AS Key, value AS Value FROM settings;")
            .ToDictionary(row => row.Key, row => row.Value, StringComparer.OrdinalIgnoreCase);

        var hotkey = TryGetString(stored, HotkeyKey);
        var themeRaw = TryGetString(stored, ThemeKey);
        var extensionsRaw = TryGetString(stored, FileExtensionsKey);
        var ruleIntervalRaw = TryGetString(stored, RuleIntervalKey);
        var backupIntervalRaw = TryGetString(stored, BackupIntervalKey);

        // The watched folders live in the roots table, not here, so that there is a single
        // source of truth for them.
        return new AppSettings
        {
            Hotkey = string.IsNullOrWhiteSpace(hotkey) ? defaults.Hotkey : hotkey!,
            Theme = TryParseTheme(themeRaw, defaults.Theme),
            FileExtensions = TryParseList(extensionsRaw) ?? defaults.FileExtensions,
            RuleIntervalHours = TryParseInt(ruleIntervalRaw, defaults.RuleIntervalHours),
            BackupIntervalDays = TryParseInt(backupIntervalRaw, defaults.BackupIntervalDays)
        };
    }

    /// <summary>Persists the whole set of preferences in one transaction.</summary>
    public void Save(AppSettings settings)
    {
        ArgumentNullException.ThrowIfNull(settings);

        using var connection = _database.Open();
        using var transaction = connection.BeginTransaction();

        var parameters = new[]
        {
            new { Key = HotkeyKey, Value = settings.Hotkey },
            new { Key = ThemeKey, Value = ((int)settings.Theme).ToString(System.Globalization.CultureInfo.InvariantCulture) },
            new { Key = FileExtensionsKey, Value = Serialize(settings.FileExtensions) },
            new { Key = RuleIntervalKey, Value = settings.RuleIntervalHours.ToString(System.Globalization.CultureInfo.InvariantCulture) },
            new { Key = BackupIntervalKey, Value = settings.BackupIntervalDays.ToString(System.Globalization.CultureInfo.InvariantCulture) }
        };

        foreach (var parameter in parameters)
        {
            connection.Execute(
                """
                INSERT INTO settings (key, value) VALUES (@Key, @Value)
                ON CONFLICT(key) DO UPDATE SET value = excluded.value;
                """,
                parameter,
                transaction);
        }

        transaction.Commit();
    }

    private static string? TryGetString(Dictionary<string, string?> stored, string key)
        => stored.TryGetValue(key, out var value) ? value : null;

    private static AppTheme TryParseTheme(string? raw, AppTheme fallback)
        => int.TryParse(raw, out var value) && Enum.IsDefined(typeof(AppTheme), value)
            ? (AppTheme)value
            : fallback;

    private static int TryParseInt(string? raw, int fallback)
        => int.TryParse(
               raw,
               System.Globalization.NumberStyles.Integer,
               System.Globalization.CultureInfo.InvariantCulture,
               out var value) && value > 0
            ? value
            : fallback;

    private static List<string>? TryParseList(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw))
        {
            return null;
        }

        try
        {
            var parsed = System.Text.Json.JsonSerializer.Deserialize<List<string>>(raw);
            if (parsed is null)
            {
                return null;
            }

            var clean = parsed
                .Where(item => !string.IsNullOrWhiteSpace(item))
                .Select(item => item.Trim())
                .Distinct(StringComparer.OrdinalIgnoreCase)
                .ToList();

            return clean;
        }
        catch (System.Text.Json.JsonException)
        {
            return null;
        }
    }

    private static string Serialize(IReadOnlyList<string> values)
        => System.Text.Json.JsonSerializer.Serialize(values);
}
