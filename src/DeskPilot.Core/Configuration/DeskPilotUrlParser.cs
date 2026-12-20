using System.Web;

namespace DeskPilot.Core.Configuration;

/// <summary>
/// Parses a <c>deskpilot://</c> URL into an <see cref="AppCommand"/>. Supported forms:
/// <c>deskpilot://</c> (open palette),
/// <c>deskpilot://search?q=&lt;text&gt;</c>,
/// <c>deskpilot://copy?path=&lt;path&gt;</c>,
/// <c>deskpilot://organize?path=&lt;path&gt;</c>.
/// Unknown or malformed commands degrade to <see cref="AppCommand.OpenPalette"/>.
/// </summary>
public static class DeskPilotUrlParser
{
    /// <summary>Scheme prefix, including the trailing "://".</summary>
    public const string UrlPrefix = "deskpilot://";

    /// <summary>Parses the URL; returns null when it is not a deskpilot: URL.</summary>
    public static AppCommand? TryParse(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw))
        {
            return null;
        }

        var trimmed = raw.Trim();
        if (!trimmed.StartsWith(UrlPrefix, StringComparison.OrdinalIgnoreCase))
        {
            return null;
        }

        var rest = trimmed[UrlPrefix.Length..];

        // deskpilot://  → open palette.
        if (string.IsNullOrEmpty(rest) || rest.StartsWith('?'))
        {
            return AppCommand.OpenPalette;
        }

        var path = rest;
        var query = string.Empty;

        var queryIndex = rest.IndexOf('?');
        if (queryIndex >= 0)
        {
            path = rest[..queryIndex];
            query = rest[(queryIndex + 1)..];
        }

        var command = path.TrimEnd('/');
        var parameters = ParseQuery(query);

        return command.ToLowerInvariant() switch
        {
            "search" => AppCommand.Search(parameter(parameters, "q") ?? string.Empty),
            "copy" => CommandWithParameter(parameters, "path", CommandKind.CopyPath) ?? AppCommand.OpenPalette,
            "organize" => CommandWithParameter(parameters, "path", CommandKind.Organize) ?? AppCommand.OpenPalette,
            _ => AppCommand.OpenPalette
        };
    }

    private static AppCommand? CommandWithParameter(
        Dictionary<string, string> parameters,
        string name,
        CommandKind kind)
    {
        if (!parameters.TryGetValue(name, out var value) || string.IsNullOrWhiteSpace(value))
        {
            return null;
        }

        return new AppCommand(kind, value);
    }

    private static string? parameter(Dictionary<string, string> parameters, string name)
        => parameters.TryGetValue(name, out var value) ? value : null;

    private static Dictionary<string, string> ParseQuery(string query)
    {
        var result = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        if (string.IsNullOrEmpty(query))
        {
            return result;
        }

        foreach (var pair in query.Split('&', StringSplitOptions.RemoveEmptyEntries))
        {
            var equals = pair.IndexOf('=');
            if (equals < 0)
            {
                continue;
            }

            var key = HttpUtility.UrlDecode(pair[..equals]);
            var value = HttpUtility.UrlDecode(pair[(equals + 1)..]);
            if (!string.IsNullOrWhiteSpace(key))
            {
                result[key] = value;
            }
        }

        return result;
    }
}