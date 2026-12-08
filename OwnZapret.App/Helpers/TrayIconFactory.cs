using System.Drawing;
using OwnZapret.Core.Models;

namespace OwnZapret.App.Helpers;

public static class TrayIconFactory
{
    private static readonly Dictionary<TrayIconState, Icon> Cache = new();
    private static Icon? _baseIcon;

    public static Icon GetIcon(ZapretState state)
    {
        var trayState = state switch
        {
            ZapretState.Active => TrayIconState.Green,
            _ => TrayIconState.Gray
        };

        return GetIcon(trayState);
    }

    public static Icon GetIcon(TrayIconState state)
    {
        if (Cache.TryGetValue(state, out var cached))
            return cached;

        var icon = state switch
        {
            TrayIconState.Green => CreateStatusIcon(Color.FromArgb(52, 211, 153)),
            _ => GetBaseIcon()
        };

        Cache[state] = icon;
        return icon;
    }

    private static Icon GetBaseIcon()
    {
        _baseIcon ??= (Icon)AppIconProvider.ApplicationIcon.Clone();
        return _baseIcon;
    }

    private static Icon CreateStatusIcon(Color statusColor)
    {
        using var bitmap = new Bitmap(16, 16);
        using var graphics = Graphics.FromImage(bitmap);
        graphics.Clear(Color.Transparent);
        graphics.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        graphics.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;

        using (var baseBitmap = GetBaseIcon().ToBitmap())
        {
            graphics.DrawImage(baseBitmap, 0, 0, 16, 16);
        }

        using var brush = new SolidBrush(statusColor);
        graphics.FillEllipse(brush, 10, 10, 5, 5);
        using var pen = new Pen(Color.FromArgb(220, 10, 10, 10), 1);
        graphics.DrawEllipse(pen, 10, 10, 5, 5);

        var handle = bitmap.GetHicon();
        var icon = Icon.FromHandle(handle);
        return (Icon)icon.Clone();
    }
}

public enum TrayIconState
{
    Gray,
    Green
}
