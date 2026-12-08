using System.Globalization;
using System.Windows;
using System.Windows.Data;
using System.Windows.Media;
using OwnZapret.Core.Models;

namespace OwnZapret.App.Converters;

public sealed class NavActiveConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        var current = value as string;
        var target = parameter as string;
        return string.Equals(current, target, StringComparison.Ordinal)
            ? new SolidColorBrush(Color.FromArgb(40, 61, 220, 132))
            : Brushes.Transparent;
    }

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        Binding.DoNothing;
}

public sealed class NavIconBrushConverter : IValueConverter
{
    private static readonly SolidColorBrush Active = new(Color.FromRgb(0x2D, 0xD4, 0xBF));
    private static readonly SolidColorBrush Idle = new(Color.FromRgb(0xCB, 0xD5, 0xE1));

    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        var current = value as string;
        var target = parameter as string;
        return string.Equals(current, target, StringComparison.Ordinal) ? Active : Idle;
    }

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        Binding.DoNothing;
}

public sealed class ZapretStateToBrushConverter : IValueConverter
{
    private static readonly SolidColorBrush Green = new(Color.FromRgb(0x34, 0xD3, 0x99));
    private static readonly SolidColorBrush Muted = new(Color.FromRgb(0x94, 0xA3, 0xB8));
    private static readonly SolidColorBrush Gray = new(Color.FromRgb(0x64, 0x74, 0x8B));

    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        if (value is not ZapretState state)
            return Gray;

        return state switch
        {
            ZapretState.Active => Green,
            ZapretState.Error => Muted,
            ZapretState.Starting or ZapretState.Stopping => Gray,
            _ => Gray
        };
    }

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        Binding.DoNothing;
}

public sealed class BoolToVisibilityConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        var visible = value is true;
        if (parameter is string s && s.Equals("invert", StringComparison.OrdinalIgnoreCase))
            visible = !visible;

        return visible ? Visibility.Visible : Visibility.Collapsed;
    }

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        Binding.DoNothing;
}

public sealed class InverseBoolConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        value is bool b ? !b : true;

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        value is bool b ? !b : false;
}

public sealed class NullToVisibilityConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        value is null or "" ? Visibility.Collapsed : Visibility.Visible;

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        Binding.DoNothing;
}
