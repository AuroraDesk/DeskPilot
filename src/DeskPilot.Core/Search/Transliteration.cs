using System.Globalization;
using System.Text;

namespace DeskPilot.Core.Search;

/// <summary>
/// Transforms Cyrillic and Latin letters into a common form so that a query typed in one
/// alphabet can match a name stored in the other ("word" matching "Ворд", "обезьяна"
/// matching "obez'yana"). Deliberately a small, deterministic table — it is used for
/// search only and must never change meaning between released versions.
/// </summary>
public static class Transliteration
{
    /// <summary>
    /// Lower-case mapping that is symmetric: it converts both Cyrillic letters to Latin
    /// equivalents and accents/digraphs to their ASCII form. The keys are single letters
    /// ({@code й} → {@code i}), and {@code ё} → {@code e}, so Russian users typing without
    /// the extra letter still match.
    /// </summary>
    private static readonly Dictionary<char, string> Map = new()
    {
        ['а'] = "a", ['б'] = "b", ['в'] = "v", ['г'] = "g", ['д'] = "d",
        ['е'] = "e", ['ё'] = "e", ['ж'] = "zh", ['з'] = "z", ['и'] = "i",
        ['й'] = "i", ['к'] = "k", ['л'] = "l", ['м'] = "m", ['н'] = "n",
        ['о'] = "o", ['п'] = "p", ['р'] = "r", ['с'] = "s", ['т'] = "t",
        ['у'] = "u", ['ф'] = "f", ['х'] = "h", ['ц'] = "ts", ['ч'] = "ch",
        ['ш'] = "sh", ['щ'] = "sch", ['ъ'] = "", ['ы'] = "y", ['ь'] = "",
        ['э'] = "e", ['ю'] = "yu", ['я'] = "ya"
    };

    /// <summary>
    /// Returns a lower-case, ASCII-only Latin key that is stable for a given source string
    /// in both scripts. Non-letter characters are dropped, so separators never matter.
    /// </summary>
    public static string ToLatinKey(string? value)
    {
        if (string.IsNullOrEmpty(value))
        {
            return string.Empty;
        }

        var sb = new StringBuilder(value.Length);

        foreach (var letter in value.ToLowerInvariant())
        {
            switch (char.GetUnicodeCategory(letter))
            {
                case UnicodeCategory.LowercaseLetter:
                    sb.Append(LatinFor(letter));
                    break;

                case UnicodeCategory.DecimalDigitNumber:
                    sb.Append(letter);
                    break;
            }
        }

        return sb.ToString();
    }

    private static string LatinFor(char letter)
        => letter is >= 'a' and <= 'z' ? letter.ToString() : Map.GetValueOrDefault(letter, string.Empty);
}