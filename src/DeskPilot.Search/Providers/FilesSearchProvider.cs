using DeskPilot.Core.Models;
using DeskPilot.Data.Repositories;

namespace DeskPilot.Search.Providers;

/// <summary>
/// Searches files indexed from the watched folders. Results are interleaved with the app
/// results by the shared scorer, so a file never wins over an equally named application.
/// </summary>
public sealed class FilesSearchProvider : CachedSearchProvider
{
    public FilesSearchProvider(ItemsRepository items)
        : base(items)
    {
    }

    public override string Name => "files";

    protected override ItemKind Kind => ItemKind.File;
}
