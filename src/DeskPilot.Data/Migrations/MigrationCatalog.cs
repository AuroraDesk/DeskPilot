namespace DeskPilot.Data.Migrations;

/// <summary>
/// One ordered schema change. The <see cref="Version"/> must be unique and strictly
/// increasing; the applied version is stored in <c>settings.schema_version</c>.
/// </summary>
internal sealed record Migration(int Version, string Name, string Sql);

/// <summary>
/// The full set of migrations. Append new entries; never edit an applied one.
/// </summary>
internal static class MigrationCatalog
{
    public const string SchemaVersionKey = "schema_version";

    public static IReadOnlyList<Migration> All { get; } =
    [
        new Migration(1, "initial-schema", """
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT
            );

            CREATE TABLE IF NOT EXISTS roots (
                id   INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL,
                kind TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS items (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                kind           TEXT    NOT NULL,
                path           TEXT    NOT NULL UNIQUE,
                name           TEXT    NOT NULL,
                name_lower     TEXT    NOT NULL,
                ext            TEXT    NOT NULL DEFAULT '',
                last_used_utc  INTEGER NULL,
                use_count      INTEGER NOT NULL DEFAULT 0
            );

            CREATE INDEX IF NOT EXISTS ix_items_name_lower ON items (name_lower);
            CREATE INDEX IF NOT EXISTS ix_items_kind ON items (kind);

            CREATE TABLE IF NOT EXISTS rules (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                name         TEXT    NOT NULL,
                enabled      INTEGER NOT NULL DEFAULT 1,
                match_json   TEXT    NOT NULL,
                action_json  TEXT    NOT NULL,
                created_utc  INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS journal (
                id      INTEGER PRIMARY KEY AUTOINCREMENT,
                ts_utc  INTEGER NOT NULL,
                rule_id INTEGER NULL,
                op      TEXT    NOT NULL,
                src     TEXT    NOT NULL,
                dst     TEXT    NULL,
                undone  INTEGER NOT NULL DEFAULT 0
            );

            CREATE INDEX IF NOT EXISTS ix_journal_ts ON journal (ts_utc);
            """)
    ];
}
