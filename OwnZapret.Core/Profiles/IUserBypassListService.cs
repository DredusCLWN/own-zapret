namespace OwnZapret.Core.Profiles;

public interface IUserBypassListService
{
    IReadOnlyList<string> LoadDomains();

    Task SaveDomainsAsync(IReadOnlyList<string> domains, CancellationToken ct = default);

    string LoadUserListText();

    Task SaveUserListTextAsync(string text, CancellationToken ct = default);

    Task EnsureMainListAsync(CancellationToken ct = default);

    /// <summary>Включает ipset-all (CDN/QUIC). Возвращает true, если файл был восстановлен и нужен перезапуск winws.</summary>
    Task<bool> EnsureIpsetAllAsync(CancellationToken ct = default);

    string GetMainListSummary();

    string GetIpsetSummary();

    BypassListsHealth GetListsHealth();

    Task<BypassListsHealth> RefreshListsAsync(CancellationToken ct = default);

    Task EnsureInitializedAsync(IEnumerable<string> additionalHosts, CancellationToken ct = default);

    string? NormalizeDomain(string raw);

    bool NeedsReloadAfterSave { get; set; }
}
