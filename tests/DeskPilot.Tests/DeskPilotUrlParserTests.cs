using DeskPilot.Core.Configuration;

namespace DeskPilot.Tests;

public sealed class DeskPilotUrlParserTests
{
    [Fact]
    public void EmptyOrNull_ReturnsNull()
    {
        Assert.Null(DeskPilotUrlParser.TryParse(null));
        Assert.Null(DeskPilotUrlParser.TryParse(string.Empty));
        Assert.Null(DeskPilotUrlParser.TryParse("   "));
    }

    [Fact]
    public void ForeignScheme_ReturnsNull()
    {
        Assert.Null(DeskPilotUrlParser.TryParse("https://example.com"));
    }

    [Fact]
    public void BareScheme_OpensPalette()
    {
        var command = DeskPilotUrlParser.TryParse("deskpilot://");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.OpenPalette, command!.Kind);
        Assert.False(command.HasPayload);
    }

    [Fact]
    public void SchemeWithSlash_OpensPalette()
    {
        var command = DeskPilotUrlParser.TryParse("deskpilot:///");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.OpenPalette, command!.Kind);
    }

    [Fact]
    public void SchemeWithQuestionMark_OpensPalette()
    {
        var command = DeskPilotUrlParser.TryParse("deskpilot://?");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.OpenPalette, command!.Kind);
    }

    [Fact]
    public void Search_ExtractsQuery()
    {
        var command = DeskPilotUrlParser.TryParse("deskpilot://search?q=%D0%BE%D1%82%D1%87%D0%B5%D1%82");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.Search, command!.Kind);
        Assert.Equal("отчет", command.Payload);
    }

    [Fact]
    public void Search_WithoutQuery_IsEmptyPayload()
    {
        var command = DeskPilotUrlParser.TryParse("deskpilot://search");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.Search, command!.Kind);
        Assert.Equal(string.Empty, command.Payload);
    }

    [Fact]
    public void Copy_ExtractsDecodedPath()
    {
        var command = DeskPilotUrlParser.TryParse(
            "deskpilot://copy?path=C%3A%5CUsers%5Cme%5CDesktop%5C%D0%BE%D1%82%D1%87%D0%B5%D1%82.docx");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.CopyPath, command!.Kind);
        Assert.Equal(@"C:\Users\me\Desktop\отчет.docx", command.Payload);
    }

    [Fact]
    public void Copy_WithoutPath_OpensPalette()
    {
        var command = DeskPilotUrlParser.TryParse("deskpilot://copy");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.OpenPalette, command!.Kind);
    }

    [Fact]
    public void Organize_ExtractsPath()
    {
        var command = DeskPilotUrlParser.TryParse("deskpilot://organize?path=C%3A%5Ctemp%5Cfile.txt");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.Organize, command!.Kind);
        Assert.Equal(@"C:\temp\file.txt", command.Payload);
    }

    [Theory]
    [InlineData("deskpilot://unknown")]
    [InlineData("deskpilot://unknown?q=hello")]
    public void UnknownCommand_OpensPalette(string url)
    {
        var command = DeskPilotUrlParser.TryParse(url);

        Assert.NotNull(command);
        Assert.Equal(CommandKind.OpenPalette, command!.Kind);
    }

    [Fact]
    public void MixedCaseScheme_IsAccepted()
    {
        var command = DeskPilotUrlParser.TryParse("DeskPilot://search?q=hello");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.Search, command!.Kind);
    }

    [Fact]
    public void QueryKeys_AreCaseInsensitive()
    {
        var command = DeskPilotUrlParser.TryParse("deskpilot://search?Q=hello");

        Assert.NotNull(command);
        Assert.Equal(CommandKind.Search, command!.Kind);
        Assert.Equal("hello", command.Payload);
    }
}