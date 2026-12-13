using Dapper;
using DeskPilot.Core.Models;
using Microsoft.Data.Sqlite;

namespace DeskPilot.Data.Repositories;

/// <summary>
/// Persistence for the <c>items</c> table. All write operations are batched inside a
/// transaction so that a large Start Menu scan stays fast.
/// </summary>
public sealed class ItemsRepository
{
    private readonly Database _database;

    public ItemsRepository(Database database)
    {
        ArgumentNullException.ThrowIfNull(database);
        _database = database;
    }

    /// <summary>Loads every item of the given kind, or all items when <paramref name="kind"/> is null.</summary>
    public IReadOnlyList<SearchItem> LoadAll(ItemKind? kind = null)
    {
        using var connection = _database.Open();

        var sql = """
            SELECT id            AS Id,
                   kind          AS Kind,
                   path          AS Path,
                   name          AS Name,
                   name_lower    AS NameLower,
                   ext           AS Ext,
                   last_used_utc AS LastUsedUtc,
                   use_count     AS UseCount
            FROM items
            """;

        if (kind is not null)
        {
            sql += " WHERE kind = @Kind";
        }

        sql += " ORDER BY name_lower;";

        var rows = kind is null
            ? connection.Query<ItemRow>(sql).ToList()
            : connection.Query<ItemRow>(sql, new { Kind = ToStorage(kind.Value) }).ToList();

        return rows.Select(r => r.ToModel()).ToList();
    }

    /// <summary>
    /// Inserts new items and refreshes the display fields of existing ones (matched by path).
    /// Usage counters and last-used timestamps are preserved.
    /// </summary>
    public void UpsertRange(IReadOnlyCollection<SearchItem> items)
    {
        ArgumentNullException.ThrowIfNull(items);
        if (items.Count == 0)
        {
            return;
        }

        using var connection = _database.Open();
        using var transaction = connection.BeginTransaction();

        connection.Execute(
            """
            INSERT INTO items (kind, path, name, name_lower, ext, last_used_utc, use_count)
            VALUES (@Kind, @Path, @Name, @NameLower, @Ext, @LastUsedUtc, @UseCount)
            ON CONFLICT(path) DO UPDATE SET
                kind       = excluded.kind,
                name       = excluded.name,
                name_lower = excluded.name_lower,
                ext        = excluded.ext;
            """,
            items.Select(i => new
            {
                Kind = ToStorage(i.Kind),
                i.Path,
                i.Name,
                i.NameLower,
                i.Ext,
                LastUsedUtc = i.LastUsedUtc?.ToUnixTimeSeconds(),
                i.UseCount
            }),
            transaction);

        transaction.Commit();
    }

    /// <summary>
    /// Removes entries of <paramref name="kind"/> whose path is not in
    /// <paramref name="keepPaths"/>. Used after a full rescan to drop deleted shortcuts.
    /// </summary>
    public int DeleteMissing(ItemKind kind, IReadOnlyCollection<string> keepPaths)
    {
        ArgumentNullException.ThrowIfNull(keepPaths);

        using var connection = _database.Open();
        using var transaction = connection.BeginTransaction();

        var keep = keepPaths.ToHashSet(StringComparer.OrdinalIgnoreCase);

        var existing = connection.Query<(long Id, string Path)>(
                "SELECT id AS Id, path AS Path FROM items WHERE kind = @Kind;",
                new { Kind = ToStorage(kind) },
                transaction)
            .ToList();

        var staleIds = existing
            .Where(row => !keep.Contains(row.Path))
            .Select(row => row.Id)
            .ToList();

        if (staleIds.Count > 0)
        {
            connection.Execute(
                "DELETE FROM items WHERE id IN @Ids;",
                new { Ids = staleIds },
                transaction);
        }

        transaction.Commit();
        return staleIds.Count;
    }

    /// <summary>
    /// Removes the given paths of <paramref name="kind"/>. Used by the file watcher when a
    /// file disappears or stops matching the extension filter.
    /// </summary>
    public int DeleteByPaths(ItemKind kind, IReadOnlyCollection<string> paths)
    {
        ArgumentNullException.ThrowIfNull(paths);
        if (paths.Count == 0)
        {
            return 0;
        }

        using var connection = _database.Open();
        using var transaction = connection.BeginTransaction();

        var affected = connection.Execute(
            "DELETE FROM items WHERE kind = @Kind AND path IN @Paths;",
            new { Kind = ToStorage(kind), Paths = paths },
            transaction);

        transaction.Commit();
        return affected;
    }

    /// <summary>Bumps the launch counter and the last-used timestamp.</summary>
    public void RecordUsage(long itemId, DateTimeOffset usedAt)
    {
        using var connection = _database.Open();
        connection.Execute(
            """
            UPDATE items
            SET use_count     = use_count + 1,
                last_used_utc = @UsedAt
            WHERE id = @Id;
            """,
            new { Id = itemId, UsedAt = usedAt.ToUnixTimeSeconds() });
    }

    /// <summary>Asynchronous <see cref="RecordUsage"/> for call sites on a UI thread.</summary>
    public Task RecordUsageAsync(long itemId, DateTimeOffset usedAt)
        => Task.Run(() => RecordUsage(itemId, usedAt));

    /// <summary>Total number of indexed items, used for diagnostics.</summary>
    public int Count()
    {
        using var connection = _database.Open();
        return connection.ExecuteScalar<int>("SELECT COUNT(*) FROM items;");
    }

    private static string ToStorage(ItemKind kind) => kind switch
    {
        ItemKind.App => "app",
        ItemKind.File => "file",
        _ => throw new ArgumentOutOfRangeException(nameof(kind), kind, "Unknown item kind.")
    };

    private static ItemKind FromStorage(string value) => value switch
    {
        "app" => ItemKind.App,
        "file" => ItemKind.File,
        _ => throw new InvalidOperationException($"Unknown item kind '{value}' stored in the database.")
    };

    /// <summary>Flat row shape for Dapper; avoids mapping into records with required members.</summary>
    private sealed class ItemRow
    {
        public long Id { get; init; }

        public string Kind { get; init; } = string.Empty;

        public string Path { get; init; } = string.Empty;

        public string Name { get; init; } = string.Empty;

        public string NameLower { get; init; } = string.Empty;

        public string Ext { get; init; } = string.Empty;

        public long? LastUsedUtc { get; init; }

        public int UseCount { get; init; }

        public SearchItem ToModel() => new()
        {
            Id = Id,
            Kind = FromStorage(Kind),
            Path = Path,
            Name = Name,
            NameLower = NameLower,
            Ext = Ext,
            LastUsedUtc = LastUsedUtc is { } seconds
                ? DateTimeOffset.FromUnixTimeSeconds(seconds)
                : null,
            UseCount = UseCount
        };
    }
}
