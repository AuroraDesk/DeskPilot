using Dapper;

namespace DeskPilot.Data.Repositories;

/// <summary>
/// One row of the <c>journal</c> table: a single applied or simulated change.
/// </summary>
public sealed record JournalEntry
{
    public required long Id { get; init; }

    public required DateTimeOffset TsUtc { get; init; }

    /// <summary>Rule that caused the change, or null for a manual run.</summary>
    public long? RuleId { get; init; }

    /// <summary><c>move</c> or <c>rename</c>.</summary>
    public required string Op { get; init; }

    public required string Src { get; init; }

    public string? Dst { get; init; }

    /// <summary>True once the change has been rolled back.</summary>
    public bool Undone { get; init; }
}

/// <summary>
/// Persistence for the <c>journal</c> table. The row is written <em>before</em> the change is
/// applied, so a crash mid-operation still leaves a trace to undo.
/// </summary>
public sealed class JournalRepository
{
    private readonly Database _database;

    public JournalRepository(Database database)
    {
        ArgumentNullException.ThrowIfNull(database);
        _database = database;
    }

    /// <summary>Writes a pending entry and returns its id.</summary>
    public long Append(long? ruleId, string op, string src, string? dst, DateTimeOffset tsUtc)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(op);
        ArgumentException.ThrowIfNullOrWhiteSpace(src);

        using var connection = _database.Open();

        return connection.ExecuteScalar<long>(
            """
            INSERT INTO journal (ts_utc, rule_id, op, src, dst, undone)
            VALUES (@TsUtc, @RuleId, @Op, @Src, @Dst, 0);
            SELECT last_insert_rowid();
            """,
            new
            {
                TsUtc = tsUtc.ToUnixTimeSeconds(),
                RuleId = ruleId,
                Op = op,
                Src = src,
                Dst = dst
            });
    }

    /// <summary>Marks an entry as rolled back.</summary>
    public void MarkUndone(long id)
    {
        using var connection = _database.Open();
        connection.Execute("UPDATE journal SET undone = 1 WHERE id = @Id;", new { Id = id });
    }

    /// <summary>
    /// Newest first. Both timestamps are inclusive when given; <see cref="long.MinValue"/> and
    /// <see cref="long.MaxValue"/> mean "no bound".
    /// </summary>
    public IReadOnlyList<JournalEntry> LoadRecent(
        long? fromUnixSeconds = null,
        long? toUnixSeconds = null,
        int limit = 200,
        bool? undone = null)
    {
        using var connection = _database.Open();

        var sql = """
            SELECT id        AS Id,
                   ts_utc    AS TsUtc,
                   rule_id   AS RuleId,
                   op        AS Op,
                   src       AS Src,
                   dst       AS Dst,
                   undone    AS Undone
            FROM journal
            WHERE 1 = 1
            """;

        var parameters = new DynamicParameters();

        if (fromUnixSeconds is { } from)
        {
            sql += " AND ts_utc >= @From";
            parameters.Add("From", from);
        }

        if (toUnixSeconds is { } to)
        {
            sql += " AND ts_utc <= @To";
            parameters.Add("To", to);
        }

        if (undone is { } flag)
        {
            sql += " AND undone = @Undone";
            parameters.Add("Undone", flag ? 1 : 0);
        }

        sql += " ORDER BY id DESC LIMIT @Limit;";
        parameters.Add("Limit", limit);

        return connection.Query<JournalRow>(sql, parameters).Select(r => r.ToEntry()).ToList();
    }

    /// <summary>Entries that have not been rolled back yet, newest first.</summary>
    public IReadOnlyList<JournalEntry> LoadActive(int limit = 200)
        => LoadRecent(limit: limit, undone: false);

    public int Count(bool? undone = null)
    {
        using var connection = _database.Open();

        var sql = "SELECT COUNT(*) FROM journal";
        if (undone is { } flag)
        {
            sql += " WHERE undone = @Undone";
        }

        return undone is { } value
            ? connection.ExecuteScalar<int>(sql, new { Undone = value ? 1 : 0 })
            : connection.ExecuteScalar<int>(sql);
    }

    /// <summary>
    /// Deletes journal rows older than <paramref name="olderThanUnixSeconds"/> that are already
    /// rolled back (<c>undone = 1</c>). Active rows are never purged, because deleting them
    /// would make their change impossible to undo.
    /// </summary>
    public int PurgeUndoneOlderThan(long olderThanUnixSeconds)
    {
        using var connection = _database.Open();
        return connection.Execute(
            "DELETE FROM journal WHERE undone = 1 AND ts_utc < @Cutoff;",
            new { Cutoff = olderThanUnixSeconds });
    }

    /// <summary>Flat row shape for Dapper.</summary>
    private sealed class JournalRow
    {
        public long Id { get; init; }

        public long TsUtc { get; init; }

        public long? RuleId { get; init; }

        public string Op { get; init; } = string.Empty;

        public string Src { get; init; } = string.Empty;

        public string? Dst { get; init; }

        public int Undone { get; init; }

        public JournalEntry ToEntry() => new()
        {
            Id = Id,
            TsUtc = DateTimeOffset.FromUnixTimeSeconds(TsUtc),
            RuleId = RuleId,
            Op = Op,
            Src = Src,
            Dst = Dst,
            Undone = Undone != 0
        };
    }
}
