using Dapper;

namespace DeskPilot.Data.Repositories;

/// <summary>
/// One row of the <c>rules</c> table, with the two logic halves still as JSON text.
/// </summary>
/// <remarks>
/// This project must not depend on <c>DeskPilot.Rules</c>, so parsing and validation of
/// <see cref="MatchJson"/> / <see cref="ActionJson"/> happen one layer up.
/// </remarks>
public sealed record RuleRecord
{
    public required long Id { get; init; }

    public required string Name { get; init; }

    public bool Enabled { get; init; }

    public required string MatchJson { get; init; }

    public required string ActionJson { get; init; }

    public required DateTimeOffset CreatedUtc { get; init; }
}

/// <summary>Persistence for the <c>rules</c> table.</summary>
public sealed class RulesRepository
{
    private readonly Database _database;

    public RulesRepository(Database database)
    {
        ArgumentNullException.ThrowIfNull(database);
        _database = database;
    }

    /// <summary>All rules, oldest first.</summary>
    public IReadOnlyList<RuleRecord> LoadAll()
    {
        using var connection = _database.Open();

        return connection.Query<RuleRow>(
            """
            SELECT id             AS Id,
                   name           AS Name,
                   enabled        AS Enabled,
                   match_json     AS MatchJson,
                   action_json    AS ActionJson,
                   created_utc    AS CreatedUtc
            FROM rules
            ORDER BY id;
            """).Select(r => r.ToRecord()).ToList();
    }

    /// <summary>Inserts a rule and returns its new id.</summary>
    public long Insert(string name, bool enabled, string matchJson, string actionJson, DateTimeOffset createdUtc)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(name);
        ArgumentException.ThrowIfNullOrWhiteSpace(matchJson);
        ArgumentException.ThrowIfNullOrWhiteSpace(actionJson);

        using var connection = _database.Open();

        return connection.ExecuteScalar<long>(
            """
            INSERT INTO rules (name, enabled, match_json, action_json, created_utc)
            VALUES (@Name, @Enabled, @MatchJson, @ActionJson, @CreatedUtc);
            SELECT last_insert_rowid();
            """,
            new
            {
                Name = name,
                Enabled = enabled ? 1 : 0,
                MatchJson = matchJson,
                ActionJson = actionJson,
                CreatedUtc = createdUtc.ToUnixTimeSeconds()
            });
    }

    /// <summary>Replaces the definition of an existing rule.</summary>
    public void Update(long id, string name, bool enabled, string matchJson, string actionJson)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(name);
        ArgumentException.ThrowIfNullOrWhiteSpace(matchJson);
        ArgumentException.ThrowIfNullOrWhiteSpace(actionJson);

        using var connection = _database.Open();

        connection.Execute(
            """
            UPDATE rules
            SET name = @Name, enabled = @Enabled, match_json = @MatchJson, action_json = @ActionJson
            WHERE id = @Id;
            """,
            new
            {
                Id = id,
                Name = name,
                Enabled = enabled ? 1 : 0,
                MatchJson = matchJson,
                ActionJson = actionJson
            });
    }

    /// <summary>Flips the enable flag.</summary>
    public void SetEnabled(long id, bool enabled)
    {
        using var connection = _database.Open();

        connection.Execute(
            "UPDATE rules SET enabled = @Enabled WHERE id = @Id;",
            new { Id = id, Enabled = enabled ? 1 : 0 });
    }

    /// <summary>Deletes a rule. Journal entries keep their reference to the old id.</summary>
    public void Delete(long id)
    {
        using var connection = _database.Open();
        connection.Execute("DELETE FROM rules WHERE id = @Id;", new { Id = id });
    }

    public int Count()
    {
        using var connection = _database.Open();
        return connection.ExecuteScalar<int>("SELECT COUNT(*) FROM rules;");
    }

    /// <summary>Flat row shape for Dapper.</summary>
    private sealed class RuleRow
    {
        public long Id { get; init; }

        public string Name { get; init; } = string.Empty;

        public int Enabled { get; init; }

        public string MatchJson { get; init; } = "{}";

        public string ActionJson { get; init; } = "{}";

        public long CreatedUtc { get; init; }

        public RuleRecord ToRecord() => new()
        {
            Id = Id,
            Name = Name,
            Enabled = Enabled != 0,
            MatchJson = MatchJson,
            ActionJson = ActionJson,
            CreatedUtc = DateTimeOffset.FromUnixTimeSeconds(CreatedUtc)
        };
    }
}
