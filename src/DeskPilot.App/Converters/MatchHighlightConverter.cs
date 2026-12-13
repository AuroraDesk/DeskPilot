using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Data;
using System.Windows.Documents;
using System.Windows.Media;

namespace DeskPilot.App.Converters;

/// <summary>
/// Turns a <see cref="HighlightRequest"/> into a <see cref="TextBlock"/> whose matched
/// ranges are rendered in the accent colour.
/// </summary>
/// <remarks>
/// A <see cref="TextBlock"/> is returned instead of an <c>InlineCollection</c> because the
/// collection type has no public constructor; the template hosts it in a ContentControl.
/// The colours follow <see cref="Services.ThemeService"/> so a theme switch is picked up.
/// </remarks>
public sealed class MatchHighlightConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        var normal = Services.ThemeService.NormalBrush;

        var block = new TextBlock
        {
            FontSize = 14,
            TextTrimming = TextTrimming.CharacterEllipsis,
            TextWrapping = TextWrapping.NoWrap,
            VerticalAlignment = VerticalAlignment.Center,
            Foreground = normal
        };

        if (value is not HighlightRequest request || string.IsNullOrEmpty(request.Text))
        {
            return block;
        }

        var text = request.Text;
        var position = 0;

        foreach (var range in request.Ranges)
        {
            var start = Math.Clamp(range.Start, 0, text.Length);
            var end = Math.Clamp(range.End, 0, text.Length);
            if (end <= start)
            {
                continue;
            }

            if (start > position)
            {
                block.Inlines.Add(new Run(text[position..start]) { Foreground = normal });
            }

            block.Inlines.Add(new Run(text[start..end])
            {
                Foreground = Services.ThemeService.MatchBrush,
                FontWeight = FontWeights.SemiBold
            });

            position = end;
        }

        if (position < text.Length)
        {
            block.Inlines.Add(new Run(text[position..]) { Foreground = normal });
        }

        return block;
    }

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture)
        => throw new NotSupportedException();
}

/// <summary>
/// Text plus the ranges to highlight; the input of <see cref="MatchHighlightConverter"/>.
/// </summary>
public sealed record HighlightRequest(string Text, IReadOnlyList<DeskPilot.Core.Search.MatchRange> Ranges);
