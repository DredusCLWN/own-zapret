namespace OwnZapret.Core.Paths;

public sealed class AppPaths
{
    public string Root { get; }
    public string ZapretDir => Path.Combine(Root, "zapret");
    public string BinDir => Path.Combine(ZapretDir, "bin");
    public string ListsDir => Path.Combine(ZapretDir, "lists");
    public string UtilsDir => Path.Combine(ZapretDir, "utils");
    public string LogsDir => Path.Combine(Root, "logs");
    public string TgWsProxyDir => Path.Combine(Root, "tg-ws-proxy");
    public string TgWsProxyDataDir => Path.Combine(TgWsProxyDir, "TgWsProxy_data");
    public string ConfigFile => Path.Combine(Root, "config.json");

    public AppPaths(string? rootOverride = null)
    {
        Root = rootOverride ?? Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "OwnZapret");
    }

    public void EnsureCreated()
    {
        Directory.CreateDirectory(Root);
        Directory.CreateDirectory(ZapretDir);
        Directory.CreateDirectory(LogsDir);
        Directory.CreateDirectory(TgWsProxyDir);
    }
}
