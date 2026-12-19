using System.Text.RegularExpressions;
using DeskPilot.Rules.Models;

namespace DeskPilot.Rules;

/// <summary>
/// Decides whether a rule matches a file. Pure and stateless: no file system access, no
/// logging, so every branch is covered by unit tests.
/// </summary>
public static partial class RuleMatcher
{
    /// <summary>
    /// True when every configured condition holds. An empty condition matches nothing on
    /// purpose — a rule must state what it applies to.
    /// </summary>
    public static bool Matches(FileRule rule, FileFacts facts, DateTimeOffset now)
    {
        ArgumentNullException.ThrowIfNull(rule);
        ArgumentNullException.ThrowIfNull(facts);

        var condition = rule.Condition;

        if (condition.IsEmpty)
        {
            return false;
        }

        if (condition.Ext is { Count: > 0 } && !MatchesExtensions(condition.Ext, facts.Ext))
        {
            return false;
        }

        if (!string.IsNullOrWhiteSpace(condition.NameRegex) && !MatchesNameRegex(condition.NameRegex!, facts.Name))
        {
            return false;
        }

        if (!string.IsNullOrWhiteSpace(condition.NameStartsWith)
            && !facts.Name.StartsWith(condition.NameStartsWith!, StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }

        if (!string.IsNullOrWhiteSpace(condition.NameEndsWith)
            && !facts.Name.EndsWith(condition.NameEndsWith!, StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }

        if (condition.SizeBytes is not null && !MatchesSize(condition.SizeBytes, facts.SizeBytes))
        {
            return false;
        }

        if (condition.ModifiedDays is not null && !MatchesAge(condition.ModifiedDays, facts.AgeInDays(now)))
        {
            return false;
        }

        if (condition.PathUnder is { Count: > 0 } && !MatchesPathUnder(condition.PathUnder, facts.Path))
        {
            return false;
        }

        return true;
    }

    private static bool MatchesExtensions(IReadOnlyList<string> configured, string ext)
    {
        foreach (var raw in configured)
        {
            if (string.IsNullOrWhiteSpace(raw))
            {
                continue;
            }

            var wanted = raw.Trim().ToLowerInvariant();
            if (!wanted.StartsWith('.'))
            {
                wanted = "." + wanted;
            }

            if (string.Equals(wanted, ext, StringComparison.Ordinal))
            {
                return true;
            }
        }

        return false;
    }

    private static bool MatchesNameRegex(string pattern, string name)
    {
        try
        {
            return Regex.IsMatch(name, pattern, RegexOptions.None, TimeSpan.FromSeconds(1));
        }
        catch (ArgumentException)
        {
            // A broken pattern must never take the whole run down.
            return false;
        }
    }

    private static bool MatchesSize(SizeCondition condition, long size)
    {
        if (condition.Gt is { } gt && size <= gt)
        {
            return false;
        }

        if (condition.Lt is { } lt && size >= lt)
        {
            return false;
        }

        return true;
    }

    private static bool MatchesAge(ModifiedDaysCondition condition, int ageInDays)
    {
        if (condition.Gt is { } gt && ageInDays <= gt)
        {
            return false;
        }

        if (condition.Lt is { } lt && ageInDays >= lt)
        {
            return false;
        }

        return true;
    }

    private static bool MatchesPathUnder(IReadOnlyList<string> roots, string path)
    {
        foreach (var raw in roots)
        {
            if (string.IsNullOrWhiteSpace(raw))
            {
                continue;
            }

            if (StartsWithDirectory(path, raw.Trim()))
            {
                return true;
            }
        }

        return false;
    }

    private static bool StartsWithDirectory(string path, string directory)
    {
        var normalizedPath = path.TrimEnd('\\');
        var normalizedRoot = directory.TrimEnd('\\');

        if (normalizedPath.Length < normalizedRoot.Length)
        {
            return false;
        }

        if (!normalizedPath.StartsWith(normalizedRoot, StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }

        return normalizedPath.Length == normalizedRoot.Length
            || normalizedPath[normalizedRoot.Length] == '\\';
    }
}
