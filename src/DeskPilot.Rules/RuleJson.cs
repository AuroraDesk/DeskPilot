using System.Text.Json;
using System.Text.Json.Serialization;
using DeskPilot.Rules.Models;

namespace DeskPilot.Rules;

/// <summary>
/// Converts rules to and from JSON. The database stores the two halves separately
/// (<c>match_json</c> and <c>action_json</c>), while an export file holds one object per rule.
/// Parsing is strict: a malformed rule is rejected with a message, never silently fixed.
/// </summary>
public static class RuleJson
{
    private static readonly JsonSerializerOptions Options = new()
    {
        PropertyNameCaseInsensitive = true,
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
        WriteIndented = true
    };

    // --- stored halves ---

    /// <summary>Serializes a condition for the <c>match_json</c> column.</summary>
    public static string SerializeCondition(RuleCondition condition)
    {
        ArgumentNullException.ThrowIfNull(condition);
        return JsonSerializer.Serialize(RuleConditionDto.From(condition), Options);
    }

    /// <summary>Serializes an action for the <c>action_json</c> column.</summary>
    public static string SerializeAction(RuleAction action)
    {
        ArgumentNullException.ThrowIfNull(action);
        return JsonSerializer.Serialize(RuleActionDto.From(action), Options);
    }

    /// <summary>Parses <c>match_json</c>. An empty or null value yields an empty condition.</summary>
    public static bool TryParseCondition(string? json, out RuleCondition condition, out string? error)
    {
        condition = new RuleCondition();
        error = null;

        if (string.IsNullOrWhiteSpace(json))
        {
            return true;
        }

        RuleConditionDto? dto;
        try
        {
            dto = JsonSerializer.Deserialize<RuleConditionDto>(json, Options);
        }
        catch (JsonException ex)
        {
            error = $"Некорректный JSON условия: {ex.Message}";
            return false;
        }

        condition = dto?.ToModel() ?? new RuleCondition();
        return true;
    }

    /// <summary>Parses <c>action_json</c>.</summary>
    public static bool TryParseAction(string? json, out RuleAction action, out string? error)
    {
        action = new RuleAction();
        error = null;

        if (string.IsNullOrWhiteSpace(json))
        {
            error = "У правила нет действия.";
            return false;
        }

        RuleActionDto? dto;
        try
        {
            dto = JsonSerializer.Deserialize<RuleActionDto>(json, Options);
        }
        catch (JsonException ex)
        {
            error = $"Некорректный JSON действия: {ex.Message}";
            return false;
        }

        if (dto is null)
        {
            error = "У правила нет действия.";
            return false;
        }

        return dto.TryToModel(out action, out error);
    }

    // --- whole rule, used by export and import ---

    /// <summary>Serializes one rule as a single JSON object.</summary>
    public static string Serialize(FileRule rule)
    {
        ArgumentNullException.ThrowIfNull(rule);
        return JsonSerializer.Serialize(RuleDto.From(rule), Options);
    }

    /// <summary>Serializes a list of rules as a JSON array.</summary>
    public static string SerializeList(IEnumerable<FileRule> rules)
    {
        ArgumentNullException.ThrowIfNull(rules);
        return JsonSerializer.Serialize(rules.Select(RuleDto.From).ToList(), Options);
    }

    /// <summary>Parses one rule from an export file.</summary>
    public static bool TryParseRule(string json, out FileRule? rule, out string? error)
    {
        rule = null;
        error = null;

        RuleDto? dto;
        try
        {
            dto = JsonSerializer.Deserialize<RuleDto>(json, Options);
        }
        catch (JsonException ex)
        {
            error = $"Некорректный JSON: {ex.Message}";
            return false;
        }

        if (dto is null)
        {
            error = "Пустой JSON.";
            return false;
        }

        if (string.IsNullOrWhiteSpace(dto.Name))
        {
            error = "У правила нет имени.";
            return false;
        }

        if (dto.Action is null || !dto.Action.TryToModel(out var action, out error))
        {
            error ??= "У правила нет действия.";
            return false;
        }

        rule = new FileRule
        {
            Id = dto.Id,
            Name = dto.Name.Trim(),
            Enabled = dto.Enabled,
            Condition = dto.Condition?.ToModel() ?? new RuleCondition(),
            Action = action,
            CreatedUtc = dto.CreatedUtc > 0
                ? DateTimeOffset.FromUnixTimeSeconds(dto.CreatedUtc)
                : DateTimeOffset.UtcNow
        };

        return true;
    }

    /// <summary>Parses a list of rules; stops at the first invalid entry.</summary>
    public static bool TryParseList(string json, out IReadOnlyList<FileRule>? rules, out string? error)
    {
        rules = null;
        error = null;

        RuleDto[]? items;
        try
        {
            items = JsonSerializer.Deserialize<RuleDto[]>(json, Options);
        }
        catch (JsonException ex)
        {
            error = $"Некорректный JSON: {ex.Message}";
            return false;
        }

        if (items is null)
        {
            error = "Ожидался массив правил.";
            return false;
        }

        var result = new List<FileRule>(items.Length);

        foreach (var dto in items)
        {
            if (!TryParseRule(JsonSerializer.Serialize(dto, Options), out var rule, out error))
            {
                return false;
            }

            result.Add(rule!);
        }

        rules = result;
        return true;
    }
}

// --- persisted shapes ---

/// <summary>Persisted condition.</summary>
public sealed class RuleConditionDto
{
    public List<string>? Ext { get; set; }

    public string? NameRegex { get; set; }

    public string? NameStartsWith { get; set; }

    public string? NameEndsWith { get; set; }

    public SizeConditionDto? SizeBytes { get; set; }

    public ModifiedDaysConditionDto? ModifiedDays { get; set; }

    public List<string>? PathUnder { get; set; }

    public static RuleConditionDto From(RuleCondition condition) => new()
    {
        Ext = condition.Ext is { Count: > 0 } ? [.. condition.Ext] : null,
        NameRegex = condition.NameRegex,
        NameStartsWith = condition.NameStartsWith,
        NameEndsWith = condition.NameEndsWith,
        SizeBytes = condition.SizeBytes is { } size ? new SizeConditionDto { Gt = size.Gt, Lt = size.Lt } : null,
        ModifiedDays = condition.ModifiedDays is { } days
            ? new ModifiedDaysConditionDto { Gt = days.Gt, Lt = days.Lt }
            : null,
        PathUnder = condition.PathUnder is { Count: > 0 } ? [.. condition.PathUnder] : null
    };

    public RuleCondition ToModel() => new()
    {
        Ext = Ext is { Count: > 0 } ? Ext : null,
        NameRegex = string.IsNullOrWhiteSpace(NameRegex) ? null : NameRegex,
        NameStartsWith = string.IsNullOrWhiteSpace(NameStartsWith) ? null : NameStartsWith,
        NameEndsWith = string.IsNullOrWhiteSpace(NameEndsWith) ? null : NameEndsWith,
        SizeBytes = SizeBytes is null ? null : new SizeCondition { Gt = SizeBytes.Gt, Lt = SizeBytes.Lt },
        ModifiedDays = ModifiedDays is null
            ? null
            : new ModifiedDaysCondition { Gt = ModifiedDays.Gt, Lt = ModifiedDays.Lt },
        PathUnder = PathUnder is { Count: > 0 } ? PathUnder : null
    };
}

/// <summary>Persisted size bounds.</summary>
public sealed class SizeConditionDto
{
    public long? Gt { get; set; }

    public long? Lt { get; set; }
}

/// <summary>Persisted age bounds.</summary>
public sealed class ModifiedDaysConditionDto
{
    public int? Gt { get; set; }

    public int? Lt { get; set; }
}

/// <summary>Persisted action.</summary>
public sealed class RuleActionDto
{
    /// <summary>Serialized as <c>move</c> or <c>rename</c>.</summary>
    public string? Type { get; set; }

    public string? Target { get; set; }

    public string? Template { get; set; }

    public static RuleActionDto From(RuleAction action) => new()
    {
        Type = action.Type == RuleActionType.Move ? "move" : "rename",
        Target = action.Target,
        Template = action.Template
    };

    public bool TryToModel(out RuleAction action, out string? error)
    {
        action = new RuleAction();
        error = null;

        switch ((Type ?? string.Empty).Trim().ToLowerInvariant())
        {
            case "move":
                if (string.IsNullOrWhiteSpace(Target))
                {
                    error = "для перемещения указана пустая целевая папка.";
                    return false;
                }

                action = new RuleAction
                {
                    Type = RuleActionType.Move,
                    Target = Target.Trim(),
                    Template = string.IsNullOrWhiteSpace(Template) ? null : Template.Trim()
                };
                return true;

            case "rename":
                action = new RuleAction
                {
                    Type = RuleActionType.Rename,
                    Template = string.IsNullOrWhiteSpace(Template) ? null : Template.Trim()
                };
                return true;

            default:
                error = $"неизвестный тип действия «{Type}» (ожидается move или rename).";
                return false;
        }
    }
}

/// <summary>Persisted whole rule, used by export and import.</summary>
public sealed class RuleDto
{
    public long Id { get; set; }

    public string? Name { get; set; }

    public bool Enabled { get; set; } = true;

    public RuleConditionDto? Condition { get; set; }

    public RuleActionDto? Action { get; set; }

    public long CreatedUtc { get; set; }

    public static RuleDto From(FileRule rule) => new()
    {
        Id = rule.Id,
        Name = rule.Name,
        Enabled = rule.Enabled,
        CreatedUtc = rule.CreatedUtc.ToUnixTimeSeconds(),
        Condition = RuleConditionDto.From(rule.Condition),
        Action = RuleActionDto.From(rule.Action)
    };
}
