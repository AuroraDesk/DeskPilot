using Dapper;

namespace DeskPilot.Data.Repositories;

/// <summary>
/// Persistence for the <c>roots</c> table: the folders whose contents are indexed.
/// </summary>
public sealed class RootsRepository
{
    /// <summary>Row kind used for folders watched by the file indexer.</summary>
    public const string FileRootKind = "file";

    private readonly Database _database;

    public RootsRepository(Database database)
    {
        ArgumentNullException.ThrowIfNull(database);
        _database = database;
    }

    /// <summary>All watched folder paths, in insertion order.</summary>
    public IReadOnlyList<string> LoadAll()
    {
        using var connection = _database.Open();
        return connection.Query<string>(
            """
            SELECT path FROM roots
            WHERE kind = @Kind
            ORDER BY id;
            """,
            new { Kind = FileRootKind }).ToList();
    }

    /// <summary>
    /// Replaces the stored list. The order given here becomes the display order.
    /// </summary>
    public void SaveAll(IReadOnlyList<string> paths)
    {
        ArgumentNullException.ThrowIfNull(paths);

        using var connection = _database.Open();
        using var transaction = connection.BeginTransaction();

        connection.Execute("DELETE FROM roots WHERE kind = @Kind;", new { Kind = FileRootKind }, transaction);

        if (paths.Count > 0)
        {
            connection.Execute(
                "INSERT INTO roots (path, kind) VALUES (@Path, @Kind);",
                paths.Select(path => new { Path = path, Kind = FileRootKind }),
                transaction);
        }

        transaction.Commit();
    }

    /// <summary>True when the table holds no rows yet, i.e. first run.</summary>
    public bool IsEmpty()
    {
        using var connection = _database.Open();
        return connection.ExecuteScalar<int>("SELECT COUNT(*) FROM roots;") == 0;
    }
}
