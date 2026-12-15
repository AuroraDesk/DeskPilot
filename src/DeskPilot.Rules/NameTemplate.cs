using System.Globalization;
using DeskPilot.Rules.Models;

namespace DeskPilot.Rules;

/// <summary>
/// Expands the <c>{date}</c>, <c>{name}</c> and <c>{ext}</c> placeholders of a rule action
/// into a concrete file name. Pure string work, no file system access.
/// </summary>
public static class NameTemplate
{
    /// <summary>Placeholder that renders the current date.</summary>
    public const string DateToken = "{date}";

    /// <summary>Placeholder that renders the file name without its extension.</summary>
    public const string NameToken = "{name}";

    /// <summary>Placeholder that renders the extension including the dot.</summary>
    public const string ExtToken = "{ext}";

    /// <summary>
    /// Builds the target file name for <paramref name="action"/> from
    /// <paramref name="facts"/>. Returns null when the result would be empty or invalid.
    /// </summary>
    public static string? Build(RuleAction action, FileFacts facts, DateTimeOffset now)
    {
        ArgumentNullException.ThrowIfNull(action);
        ArgumentNullException.ThrowIfNull(facts);

        var template = string.IsNullOrWhiteSpace(action.Template)
            ? RuleAction.DefaultTemplate
            : action.Template!;

        var name = Path.GetFileNameWithoutExtension(facts.Name);
        var ext = facts.Ext;

        // {date} is rendered in the local time zone, which is what the user expects to see.
        var date = now.ToLocalTime().ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);

        var result = template
            .Replace(DateToken, date, StringComparison.OrdinalIgnoreCase)
            .Replace(NameToken, name, StringComparison.OrdinalIgnoreCase)
            .Replace(ExtToken, ext, StringComparison.OrdinalIgnoreCase);

        result = result.Trim().TrimStart('.');

        return IsValidFileName(result) ? result : null;
    }

    /// <summary>
    /// Appends <c>(1)</c>, <c>(2)</c>… before the extension until <paramref name="exists"/>
    /// returns false. The first candidate is the name itself.
    /// </summary>
    public static string ResolveConflict(
        string fileName,
        Func<string, bool> exists,
        int maxAttempts = 999)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(fileName);
        ArgumentNullException.ThrowIfNull(exists);

        if (!exists(fileName))
        {
            return fileName;
        }

        var dot = fileName.LastIndexOf('.');
        var stem = dot > 0 ? fileName[..dot] : fileName;
        var suffix = dot > 0 ? fileName[dot..] : string.Empty;

        for (var attempt = 1; attempt <= maxAttempts; attempt++)
        {
            var candidate = $"{stem}({attempt.ToString(CultureInfo.InvariantCulture)}){suffix}";
            if (!exists(candidate))
            {
                return candidate;
            }
        }

        throw new InvalidOperationException(
            $"Could not find a free file name for '{fileName}' after {maxAttempts} attempts.");
    }

    private static bool IsValidFileName(string value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return false;
        }

        foreach (var ch in value)
        {
            if (ch < 32 || Path.GetInvalidFileNameChars().Contains(ch))
            {
                return false;
            }
        }

        return true;
    }
}
