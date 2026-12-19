using System.Globalization;
using System.Text;
using DeskPilot.Rules.Models;

namespace DeskPilot.Rules;

/// <summary>
/// Renders a <see cref="RuleCondition"/> as a short Russian sentence for the rules list.
/// </summary>
public static class RuleConditionText
{
    /// <summary>Human readable summary, or "нет условий" when nothing is configured.</summary>
    public static string Format(RuleCondition condition)
    {
        ArgumentNullException.ThrowIfNull(condition);

        if (condition.IsEmpty)
        {
            return "нет условий";
        }

        var parts = new List<string>();

        if (condition.Ext is { Count: > 0 })
        {
            parts.Add("расширение: " + string.Join(", ", condition.Ext.Select(NormalizeExtension)));
        }

        if (!string.IsNullOrWhiteSpace(condition.NameRegex))
        {
            parts.Add("имя ~ " + condition.NameRegex);
        }

        if (!string.IsNullOrWhiteSpace(condition.NameStartsWith))
        {
            parts.Add("имя начинается с «" + condition.NameStartsWith + "»");
        }

        if (!string.IsNullOrWhiteSpace(condition.NameEndsWith))
        {
            parts.Add("имя заканчивается на «" + condition.NameEndsWith + "»");
        }

        if (condition.SizeBytes is { } size)
        {
            parts.Add("размер: " + FormatSize(size));
        }

        if (condition.ModifiedDays is { } days)
        {
            parts.Add("возраст: " + FormatAge(days));
        }

        if (condition.PathUnder is { Count: > 0 })
        {
            parts.Add("в папке: " + string.Join(", ", condition.PathUnder));
        }

        return string.Join("; ", parts);
    }

    private static string NormalizeExtension(string value)
    {
        var trimmed = value.Trim();
        return trimmed.StartsWith('.') ? trimmed : "." + trimmed;
    }

    private static string FormatSize(SizeCondition size)
    {
        var parts = new List<string>(2);

        if (size.Gt is { } gt)
        {
            parts.Add("> " + gt.ToString(CultureInfo.InvariantCulture) + " Б");
        }

        if (size.Lt is { } lt)
        {
            parts.Add("< " + lt.ToString(CultureInfo.InvariantCulture) + " Б");
        }

        return string.Join(" и ", parts);
    }

    private static string FormatAge(ModifiedDaysCondition days)
    {
        var parts = new List<string>(2);

        if (days.Gt is { } gt)
        {
            parts.Add("старше " + gt.ToString(CultureInfo.InvariantCulture) + " дн.");
        }

        if (days.Lt is { } lt)
        {
            parts.Add("младше " + lt.ToString(CultureInfo.InvariantCulture) + " дн.");
        }

        return string.Join(" и ", parts);
    }
}
