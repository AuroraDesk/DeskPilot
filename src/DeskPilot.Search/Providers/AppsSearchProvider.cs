using DeskPilot.Core.Models;
using DeskPilot.Data.Repositories;

namespace DeskPilot.Search.Providers;

/// <summary>
/// Searches indexed Start Menu applications.
/// </summary>
public sealed class AppsSearchProvider : CachedSearchProvider
{
    public AppsSearchProvider(ItemsRepository items)
        : base(items)
    {
    }

    public override string Name => "apps";

    protected override ItemKind Kind => ItemKind.App;
}
