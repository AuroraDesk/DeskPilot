using DeskPilot.Data.Repositories;
using DeskPilot.Rules.Models;

namespace DeskPilot.Rules;

/// <summary>
/// Loads rules from the database and writes them back, hiding the JSON columns. Rules whose
/// stored JSON cannot be parsed are skipped and reported, so one bad row cannot break the
/// whole list.
/// </summary>
/// <remarks>
/// This project has no logging dependency on purpose: the caller decides what to log from
/// the returned <c>broken</c> list and from the store's return values.
/// </remarks>
public sealed class RuleStore
{
    private readonly RulesRepository _repository;

    public RuleStore(RulesRepository repository)
    {
        ArgumentNullException.ThrowIfNull(repository);
        _repository = repository;
    }

    /// <summary>
    /// Every rule that could be parsed. <paramref name="broken"/> receives one message per
    /// unreadable row.
    /// </summary>
    public IReadOnlyList<FileRule> LoadAll(out IReadOnlyList<string> broken)
    {
        var problems = new List<string>();
        var rules = new List<FileRule>();

        foreach (var record in _repository.LoadAll())
        {
            var conditionOk = RuleJson.TryParseCondition(record.MatchJson, out var condition, out var conditionError);
            var actionOk = RuleJson.TryParseAction(record.ActionJson, out var action, out var actionError);

            if (!conditionOk || !actionOk)
            {
                var error = conditionError ?? actionError ?? "не удалось разобрать правило.";
                problems.Add($"правило #{record.Id} «{record.Name}»: {error}");
                continue;
            }

            rules.Add(new FileRule
            {
                Id = record.Id,
                Name = record.Name,
                Enabled = record.Enabled,
                Condition = condition,
                Action = action,
                CreatedUtc = record.CreatedUtc
            });
        }

        broken = problems;
        return rules;
    }

    /// <summary>Inserts a rule and returns its id.</summary>
    public long Add(FileRule rule)
    {
        ArgumentNullException.ThrowIfNull(rule);

        return _repository.Insert(
            rule.Name,
            rule.Enabled,
            RuleJson.SerializeCondition(rule.Condition),
            RuleJson.SerializeAction(rule.Action),
            rule.CreatedUtc == default ? DateTimeOffset.UtcNow : rule.CreatedUtc);
    }

    /// <summary>Replaces an existing rule; inserts it when it has no id yet.</summary>
    public long Save(FileRule rule)
    {
        ArgumentNullException.ThrowIfNull(rule);

        if (rule.Id <= 0)
        {
            return Add(rule);
        }

        _repository.Update(
            rule.Id,
            rule.Name,
            rule.Enabled,
            RuleJson.SerializeCondition(rule.Condition),
            RuleJson.SerializeAction(rule.Action));

        return rule.Id;
    }

    public void SetEnabled(long id, bool enabled) => _repository.SetEnabled(id, enabled);

    public void Delete(long id) => _repository.Delete(id);

    /// <summary>Number of stored rules, including unreadable ones.</summary>
    public int Count() => _repository.Count();
}
