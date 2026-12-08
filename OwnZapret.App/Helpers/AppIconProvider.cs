using System.Drawing;
using System.IO;

namespace OwnZapret.App.Helpers;

public static class AppIconProvider
{
    private static Icon? _applicationIcon;

    public static Icon ApplicationIcon =>
        _applicationIcon ??= LoadApplicationIcon();

    private static Icon LoadApplicationIcon()
    {
        var icoPath = Path.Combine(AppContext.BaseDirectory, "Assets", "app.ico");
        if (!File.Exists(icoPath))
            throw new FileNotFoundException("Не найден Assets/app.ico", icoPath);

        using var stream = File.OpenRead(icoPath);
        return new Icon(stream);
    }
}
