using System.Data.OleDb;
using System.IO;
using System.Runtime.Versioning;
using DeskPilot.Core.Models;
using DeskPilot.Core.Search;
using DeskPilot.Search;
using Microsoft.Extensions.Logging;

namespace DeskPilot.Shell.Search;

/// <summary>
/// Searches the Windows Search index (the same backend the Start menu and Explorer use) by
/// querying the <c>Search.CollatorDSO</c> OLE DB provider. This lets the palette find files
/// anywhere the Windows indexer knows about, without scanning the disk itself.
/// <para>
/// The provider is deliberately best-effort: if the Windows Search service is disabled or
/// the OLE DB query fails, <see cref="SearchAsync"/> returns an empty list and DeskPilot
/// keeps working with its own index. Nothing here touches the disk.
/// </para>
/// </summary>
[SupportedOSPlatform("windows")]
public sealed class WindowsSearchProvider : ISearchProvider
{
    private const string ConnectionString =
        "Provider=Search.CollatorDSO;Extended Properties='Application=Windows'";

    private const int DefaultQueryLimit = 200;

    private readonly ILogger<WindowsSearchProvider>? _logger;

    public WindowsSearchProvider(ILogger<WindowsSearchProvider>? logger = null)
    {
        _logger = logger;
    }

    public string Name => "windows-index";

    /// <summary>
    /// Queries the Windows index for files whose name matches <paramref name="query"/>. The
    /// query runs on a background thread because the OLE DB provider is not free-threaded.
    /// </summary>
    public async Task<IReadOnlyList<SearchResult>> SearchAsync(
        string query,
        int limit,
        CancellationToken cancellationToken = default)
    {
        if (string.IsNullOrWhiteSpace(query))
        {
            return [];
        }

        var limitValue = Math.Clamp(limit, 1, DefaultQueryLimit);

        try
        {
            var rows = await Task.Run(
                () => QueryIndex(query, limitValue, cancellationToken),
                cancellationToken).ConfigureAwait(false);
            return rows;
        }
        catch (OperationCanceledException)
        {
            throw;
        }
        catch (Exception ex) when (ex is OleDbException or InvalidOperationException or ArgumentException)
        {
            _logger?.LogDebug(ex, "Windows Search provider failed; falling back to the local index.");
            return [];
        }
    }

    private List<SearchResult> QueryIndex(string query, int limit, CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();

        using var connection = new OleDbConnection(ConnectionString);
        connection.Open();

        // SELECT with a literal TOP is fine here: limit is always a bounded integer and is
        // never interpolated from user input. Match by file name, path or document content.
        var sql = """
            SELECT TOP {limit} System.ItemPathDisplay, System.FileName
            FROM SYSTEMINDEX
            WHERE SCOPE = 'file:'
              AND (System.FileName LIKE ?
                   OR System.ItemPathDisplay LIKE ?
                   OR FREETEXT(System.Search.AutoSummary, ?))
            """.Replace("{limit}", limit.ToString(System.Globalization.CultureInfo.InvariantCulture));

        var pattern = "%" + query.Trim() + "%";

        using var command = new OleDbCommand(sql, connection);
        command.Parameters.Add(new OleDbParameter("@name", OleDbType.VarWChar) { Value = pattern });
        command.Parameters.Add(new OleDbParameter("@path", OleDbType.VarWChar) { Value = pattern });
        command.Parameters.Add(new OleDbParameter("@text", OleDbType.VarWChar) { Value = query.Trim() });

        using var reader = command.ExecuteReader();

        var results = new List<SearchResult>(limit);
        var now = DateTimeOffset.UtcNow;

        int row = 0;
        while (reader.Read() && row < limit)
        {
            cancellationToken.ThrowIfCancellationRequested();

            var path = reader.GetValue(0) as string;
            var fileName = reader.IsDBNull(1) ? null : reader.GetString(1);

            if (string.IsNullOrWhiteSpace(path) || string.IsNullOrWhiteSpace(fileName))
            {
                continue;
            }

            var name = fileName.Trim();

            // Reuse the same ranker as the other providers so results mix consistently. A
            // match found via document content (not the file name) gets a weak substring
            // score with no highlight, so it still appears below name matches.
            var score = SearchScorer.Evaluate(query, name, 0, null, now)
                        ?? new ScoreResult(
                            SearchScorer.SubstringScore,
                            MatchKind.Substring,
                            []);

            results.Add(new SearchResult
            {
                Item = new SearchItem
                {
                    // Id = 0 means "never persisted/recorded", which the UI already tolerates.
                    Kind = ItemKind.File,
                    Path = path,
                    Name = name,
                    NameLower = name.ToLowerInvariant(),
                    Ext = Path.GetExtension(name).ToLowerInvariant()
                },
                Score = score.Score,
                Match = score.Match,
                Highlights = score.Highlights
            });

            row++;
        }

        return results;
    }
}