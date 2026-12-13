using DeskPilot.Core.Security;

namespace DeskPilot.Tests;

/// <summary>
/// The guard is the only thing standing between a rule and the user's system files, so its
/// boundaries are pinned down here.
/// </summary>
public sealed class PathGuardTests
{
    private readonly PathGuard _guard = new(@"C:\Users\Me");

    [Theory]
    [InlineData(@"C:\Windows")]
    [InlineData(@"C:\Windows\System32\notepad.exe")]
    [InlineData(@"C:\Program Files")]
    [InlineData(@"C:\Program Files\App\app.exe")]
    [InlineData(@"C:\Program Files (x86)\App\app.exe")]
    [InlineData(@"C:\$Recycle.Bin\deleted.txt")]
    [InlineData(@"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\a.lnk")]
    public void IsForbidden_RejectsSystemLocations(string path)
        => Assert.True(_guard.IsForbidden(path));

    [Fact]
    public void IsForbidden_RespectsDirectoryBoundaries()
    {
        // C:\WindowsApps must not be caught by the C:\Windows rule.
        Assert.False(_guard.IsForbidden(@"C:\WindowsApps\app.exe"));
        Assert.False(_guard.IsForbidden(@"C:\Program FilesExtra\app.exe"));
    }

    [Fact]
    public void IsForbidden_RejectsAnotherUsersProfile()
    {
        Assert.True(_guard.IsForbidden(@"C:\Users\Other\Documents\notes.txt"));
        Assert.True(_guard.IsForbidden(@"C:\Users\Other"));
    }

    [Fact]
    public void IsForbidden_AllowsOwnProfile()
    {
        Assert.False(_guard.IsForbidden(@"C:\Users\Me\Documents\notes.txt"));
        Assert.False(_guard.IsForbidden(@"C:\Users\Me\Downloads\setup.exe"));
    }

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("   ")]
    public void IsForbidden_RejectsEmptyPaths(string? path)
        => Assert.True(_guard.IsForbidden(path));

    [Fact]
    public void IsInside_UsesDirectoryBoundaries()
    {
        Assert.True(_guard.IsInside(@"C:\Users\Me\Downloads\a.txt", @"C:\Users\Me\Downloads"));
        Assert.True(_guard.IsInside(@"C:\Users\Me\Downloads", @"C:\Users\Me\Downloads"));
        Assert.False(_guard.IsInside(@"C:\Users\Me\DownloadsExtra\a.txt", @"C:\Users\Me\Downloads"));
    }

    [Fact]
    public void IsAllowed_RequiresOneOfTheConfiguredRoots()
    {
        string[] roots = [@"C:\Users\Me\Downloads", @"D:\Inbox"];

        Assert.True(_guard.IsAllowed(@"C:\Users\Me\Downloads\a.txt", roots));
        Assert.True(_guard.IsAllowed(@"D:\Inbox\sub\b.txt", roots));
        Assert.False(_guard.IsAllowed(@"C:\Users\Me\Documents\a.txt", roots));
    }

    [Fact]
    public void IsAllowed_RejectsForbiddenLocationEvenWhenItIsAConfiguredRoot()
    {
        string[] roots = [@"C:\Windows\Temp"];

        Assert.False(_guard.IsAllowed(@"C:\Windows\Temp\a.log", roots));
    }
}
