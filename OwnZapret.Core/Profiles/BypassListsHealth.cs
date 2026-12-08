namespace OwnZapret.Core.Profiles;

public enum IpsetListState
{
    Missing,
    Disabled,
    Any,
    Loaded
}

public sealed class BypassListsHealth
{
    public IpsetListState IpsetState { get; init; }

    public bool MainListOk { get; init; }

    public int MainListLineCount { get; init; }

    public int UserDomainCount { get; init; }

    public bool NeedsZapretReload { get; init; }

    public string MainListSummary { get; init; } = "";

    public string IpsetSummary { get; init; } = "";

    public string UserListSummary { get; init; } = "";

    public bool IsHealthy => MainListOk && IpsetState == IpsetListState.Loaded;

    public string HealthHint => IpsetState switch
    {
        IpsetListState.Disabled =>
            "ipset выключен — сайты могут открываться, но не догружать CDN/API. Нажмите «Восстановить списки».",
        IpsetListState.Missing =>
            "ipset-all.txt не найден. Восстановите списки.",
        IpsetListState.Any =>
            "ipset в режиме any — обход агрессивный. Обычно лучше loaded.",
        _ when !MainListOk =>
            "Основной list-general.txt отсутствует или слишком мал.",
        _ => ""
    };
}
