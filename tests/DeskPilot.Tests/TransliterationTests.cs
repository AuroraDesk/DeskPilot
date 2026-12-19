using DeskPilot.Core.Search;
using Xunit;

namespace DeskPilot.Tests;

public sealed class TransliterationTests
{
    [Theory]
    [InlineData("Ворд", "vord")]
    [InlineData("Привет", "privet")]
    [InlineData("Обезьяна", "obezyana")]
    [InlineData("день", "den")]
    public void ToLatinKey_CyrillicBecomesAscii(string source, string expected)
    {
        Assert.Equal(expected, Transliteration.ToLatinKey(source));
    }

    [Fact]
    public void ToLatinKey_IsSymmetricWithSameLatinWord()
    {
        // "privet" and "привет" both collapse to the same ASCII key.
        Assert.Equal(
            Transliteration.ToLatinKey("Привет"),
            Transliteration.ToLatinKey("privet"));
    }

    [Theory]
    [InlineData("word")]
    [InlineData("Word")]
    [InlineData("Привет")]
    [InlineData("")]
    public void ToLatinKey_ReturnsLowerCase(string source)
    {
        Assert.Equal(Transliteration.ToLatinKey(source), Transliteration.ToLatinKey(source.ToLowerInvariant()));
    }

    [Fact]
    public void ToLatinKey_DropsSeparatorsAndPunctuation()
    {
        Assert.Equal("mashamedved", Transliteration.ToLatinKey("Маша — медведь!"));
    }

    [Fact]
    public void ToLatinKey_KeepsDigits()
    {
        Assert.Equal("v22", Transliteration.ToLatinKey("В22"));
    }

    [Fact]
    public void ToLatinKey_EmptyInputReturnsEmpty()
    {
        Assert.Equal(string.Empty, Transliteration.ToLatinKey(string.Empty));
        Assert.Equal(string.Empty, Transliteration.ToLatinKey(null));
    }

    [Fact]
    public void ToLatinKey_IsSymmetricBetweenCyrillicAndLatinLettersThatMateDirectly()
    {
        // A single Latin letter and its Cyrillic counterpart produce the same key.
        Assert.Equal(Transliteration.ToLatinKey("a"), Transliteration.ToLatinKey("а"));
    }

    [Fact]
    public void ToLatinKey_DropsSoftAndHardSigns()
    {
        Assert.Equal(Transliteration.ToLatinKey("день"), Transliteration.ToLatinKey("ден"));
    }
}