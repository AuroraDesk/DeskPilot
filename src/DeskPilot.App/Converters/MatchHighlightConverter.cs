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
/// </remarks>
public sealed class MatchHighlightConverter : IValueConverter
{
    public Brush NormalBrush { get; set; } = new SolidColorBrush(Color.FromRgb(0xE2, 0xE8, 0xF0));

    /// <summary>
    /// Amber is used instead of a blue accent because the selected row already has a blue
    /// background, which would swallow a blue highlight.
    /// </summary>
    public Brush MatchBrush { get; set; } = new SolidColorBrush(Color.FromRgb(0xFB, 0xBF, 0x24));

    public FontWeight MatchWeight { get; set; } = FontWeights.SemiBold;

    public double FontSize { get; set; } = 14;

    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        var block = new TextBlock
        {
            FontSize = FontSize,
            TextTrimming = TextTrimming.CharacterEllipsis,
            TextWrapping = TextWrapping.NoWrap,
            VerticalAlignment = VerticalAlignment.Center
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
                block.Inlines.Add(new Run(text[position..start]) { Foreground = NormalBrush });
            }

            block.Inlines.Add(new Run(text[start..end])
            {
                Foreground = MatchBrush,
                FontWeight = MatchWeight
            });

            position = end;
        }

        if (position < text.Length)
        {
            block.Inlines.Add(new Run(text[position..]) { Foreground = NormalBrush });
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
