using OwnZapret.Core.Paths;
using OwnZapret.Core.Security;

namespace OwnZapret.Core.Profiles;

public sealed class UserBypassListService : IUserBypassListService
{
    private const string PlaceholderDomain = "domain.example.abc";
    private const string IpsetPlaceholder = "203.0.113.113/32";
    private const long MainListMinBytes = 100_000;
    private const long IpsetMinBytes = 10_000;
    private const string IpsetDownloadUrl =
        "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/refs/heads/main/.service/ipset-service.txt";
    private const string UserListHeader = "# Own Zapret — дополнительные домены (list-general-user.txt)";

    public static readonly string DefaultUserListText = string.Join(
        '\n',
        "soundcloud.com",
        "sndcdn.com",
        "api-v2.soundcloud.com",
        "main.aboba-net.pages.dev",
        "pages.dev");

    private readonly AppPaths _paths;

    public UserBypassListService(AppPaths paths) => _paths = paths;

    public bool NeedsReloadAfterSave { get; set; }

    private string UserListFilePath => Path.Combine(_paths.ListsDir, "list-general-user.txt");

    private string MainListFilePath => Path.Combine(_paths.ListsDir, "list-general.txt");

    private string IpsetAllFilePath => Path.Combine(_paths.ListsDir, "ipset-all.txt");

    private string IpsetBackupFilePath => IpsetAllFilePath + ".backup";

    public IReadOnlyList<string> LoadDomains() => ParseDomains(ReadUserLines());

    public string LoadUserListText()
    {
        FlowsealEnvironment.Prepare(_paths);
        if (!File.Exists(UserListFilePath))
            return DefaultUserListText;

        var domains = ParseDomains(ReadUserLines());
        if (domains.Count == 0)
            return DefaultUserListText;

        return string.Join(Environment.NewLine, domains);
    }

    public async Task SaveUserListTextAsync(string text, CancellationToken ct = default)
    {
        FlowsealEnvironment.Prepare(_paths);
        Directory.CreateDirectory(_paths.ListsDir);

        var domains = ParseDomains(SplitLines(text));
        if (domains.Count == 0)
            domains = [PlaceholderDomain];

        var lines = new List<string> { UserListHeader };
        lines.AddRange(domains);

        await File.WriteAllLinesAsync(UserListFilePath, lines, ct).ConfigureAwait(false);
        NeedsReloadAfterSave = true;
    }

    public async Task SaveDomainsAsync(IReadOnlyList<string> domains, CancellationToken ct = default)
    {
        var text = domains.Count == 0
            ? DefaultUserListText
            : string.Join(Environment.NewLine, NormalizeDomains(domains));

        await SaveUserListTextAsync(text, ct).ConfigureAwait(false);
    }

    public async Task EnsureMainListAsync(CancellationToken ct = default)
    {
        FlowsealEnvironment.Prepare(_paths);
        Directory.CreateDirectory(_paths.ListsDir);

        if (File.Exists(MainListFilePath) &&
            new FileInfo(MainListFilePath).Length >= MainListMinBytes)
        {
            return;
        }

        var bundled = FindBundledMainListPath();
        if (bundled is null)
            return;

        File.Copy(bundled, MainListFilePath, overwrite: true);
        await Task.CompletedTask;
    }

    public async Task<bool> EnsureIpsetAllAsync(CancellationToken ct = default)
    {
        FlowsealEnvironment.Prepare(_paths);
        Directory.CreateDirectory(_paths.ListsDir);

        if (File.Exists(IpsetAllFilePath) && !IsIpsetDisabled(IpsetAllFilePath))
            return false;

        if (TryRestoreIpsetFrom(IpsetBackupFilePath))
            return true;

        var bundledBackup = FindBundledIpsetBackupPath();
        if (bundledBackup is not null && TryRestoreIpsetFrom(bundledBackup))
            return true;

        try
        {
            await DownloadIpsetAllAsync(IpsetAllFilePath, ct).ConfigureAwait(false);
            DownloadGuards.EnsureMinimumSize(IpsetAllFilePath, IpsetMinBytes, "ipset-all.txt");
            File.Copy(IpsetAllFilePath, IpsetBackupFilePath, overwrite: true);
            NeedsReloadAfterSave = true;
            return true;
        }
        catch
        {
            return false;
        }
    }

    public string GetIpsetSummary()
    {
        if (!File.Exists(IpsetAllFilePath))
            return "ipset-all: не найден";

        if (IsIpsetDisabled(IpsetAllFilePath))
            return "ipset-all: выкл (CDN/QUIC могут не догружаться)";

        var info = new FileInfo(IpsetAllFilePath);
        if (info.Length == 0)
            return "ipset-all: режим any";

        var lines = 0;
        foreach (var _ in File.ReadLines(IpsetAllFilePath))
            lines++;

        var sizeMb = info.Length / (1024.0 * 1024.0);
        return $"{lines:N0} подсетей · ipset-all.txt · {sizeMb:F1} МБ";
    }

    public BypassListsHealth GetListsHealth()
    {
        FlowsealEnvironment.Prepare(_paths);

        var mainOk = File.Exists(MainListFilePath) &&
                     new FileInfo(MainListFilePath).Length >= MainListMinBytes;
        var mainLines = 0;
        if (mainOk)
        {
            foreach (var _ in File.ReadLines(MainListFilePath))
                mainLines++;
        }

        var userDomains = LoadDomains();
        var ipsetState = ResolveIpsetState();

        return new BypassListsHealth
        {
            MainListOk = mainOk,
            MainListLineCount = mainLines,
            UserDomainCount = userDomains.Count,
            IpsetState = ipsetState,
            NeedsZapretReload = NeedsReloadAfterSave,
            MainListSummary = GetMainListSummary(),
            IpsetSummary = GetIpsetSummary(),
            UserListSummary = userDomains.Count > 0
                ? $"{userDomains.Count} доменов · list-general-user.txt"
                : "Доп. список пуст"
        };
    }

    public async Task<BypassListsHealth> RefreshListsAsync(CancellationToken ct = default)
    {
        await EnsureMainListAsync(ct).ConfigureAwait(false);
        await EnsureIpsetAllAsync(ct).ConfigureAwait(false);
        return GetListsHealth();
    }

    private IpsetListState ResolveIpsetState()
    {
        if (!File.Exists(IpsetAllFilePath))
            return IpsetListState.Missing;

        var info = new FileInfo(IpsetAllFilePath);
        if (info.Length == 0)
            return IpsetListState.Any;

        if (IsIpsetDisabled(IpsetAllFilePath))
            return IpsetListState.Disabled;

        return IpsetListState.Loaded;
    }

    private bool TryRestoreIpsetFrom(string sourcePath)
    {
        if (!File.Exists(sourcePath) || new FileInfo(sourcePath).Length < IpsetMinBytes)
            return false;

        File.Copy(sourcePath, IpsetAllFilePath, overwrite: true);
        if (!string.Equals(sourcePath, IpsetBackupFilePath, StringComparison.OrdinalIgnoreCase))
            File.Copy(sourcePath, IpsetBackupFilePath, overwrite: true);

        NeedsReloadAfterSave = true;
        return true;
    }

    private static bool IsIpsetDisabled(string path)
    {
        if (!File.Exists(path))
            return true;

        var info = new FileInfo(path);
        if (info.Length == 0)
            return false;

        if (info.Length > 256)
            return false;

        return File.ReadAllText(path).Contains(IpsetPlaceholder, StringComparison.Ordinal);
    }

    private static async Task DownloadIpsetAllAsync(string destinationPath, CancellationToken ct)
    {
        DownloadGuards.EnsureTrustedGitHubUrl(IpsetDownloadUrl);

        using var client = new HttpClient { Timeout = TimeSpan.FromMinutes(2) };
        client.DefaultRequestHeaders.TryAddWithoutValidation("User-Agent", "OwnZapret/1.0");

        await using var stream = await client.GetStreamAsync(IpsetDownloadUrl, ct).ConfigureAwait(false);
        await using var file = File.Create(destinationPath);
        await stream.CopyToAsync(file, ct).ConfigureAwait(false);
    }

    private static string? FindBundledIpsetBackupPath()
    {
        var baseDir = AppContext.BaseDirectory.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        var candidates = new[]
        {
            Path.Combine(baseDir, "flowseal", "lists", "ipset-all.txt.backup"),
            Path.Combine(baseDir, "flowseal", "lists", "ipset-all.txt"),
            Path.GetFullPath(Path.Combine(baseDir, "..", "flowseal", "lists", "ipset-all.txt.backup")),
            Path.GetFullPath(Path.Combine(baseDir, "..", "..", "..", "flowseal", "lists", "ipset-all.txt.backup")),
        };

        foreach (var path in candidates)
        {
            if (File.Exists(path) && new FileInfo(path).Length >= IpsetMinBytes && !IsIpsetDisabled(path))
                return path;
        }

        return null;
    }

    public string GetMainListSummary()
    {
        if (!File.Exists(MainListFilePath))
            return "Основной список не найден";

        var lines = 0;
        foreach (var _ in File.ReadLines(MainListFilePath))
            lines++;

        var sizeMb = new FileInfo(MainListFilePath).Length / (1024.0 * 1024.0);
        return $"{lines:N0} доменов · list-general.txt · {sizeMb:F1} МБ";
    }

    public async Task EnsureInitializedAsync(IEnumerable<string> additionalHosts, CancellationToken ct = default)
    {
        await EnsureMainListAsync(ct).ConfigureAwait(false);
        await EnsureIpsetAllAsync(ct).ConfigureAwait(false);

        var current = LoadDomains();
        if (!IsPlaceholderOnly(current))
            return;

        var merged = NormalizeDomains(
            ParseDomains(SplitLines(DefaultUserListText))
                .Concat(additionalHosts.Where(h => !string.IsNullOrWhiteSpace(h))));

        if (merged.Count == 0)
            merged = ParseDomains(SplitLines(DefaultUserListText)).ToList();

        await SaveUserListTextAsync(string.Join(Environment.NewLine, merged), ct).ConfigureAwait(false);
    }

    public string? NormalizeDomain(string raw)
    {
        var normalized = NormalizeDomains([raw]);
        return normalized.Count > 0 ? normalized[0] : null;
    }

    private IEnumerable<string> ReadUserLines() =>
        File.Exists(UserListFilePath) ? File.ReadAllLines(UserListFilePath) : [];

    private static IEnumerable<string> SplitLines(string text) =>
        text.Replace("\r\n", "\n", StringComparison.Ordinal)
            .Replace('\r', '\n')
            .Split('\n', StringSplitOptions.None);

    public static IReadOnlyList<string> ParseDomains(IEnumerable<string> lines)
    {
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var result = new List<string>();

        foreach (var line in lines)
        {
            var trimmed = line.Trim();
            if (trimmed.Length == 0 || trimmed.StartsWith('#'))
                continue;

            var host = NormalizeHost(trimmed);
            if (host.Length == 0 || !seen.Add(host))
                continue;

            result.Add(host);
        }

        return result;
    }

    internal static List<string> NormalizeDomains(IEnumerable<string> domains)
    {
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var result = new List<string>();

        foreach (var domain in domains)
        {
            var host = NormalizeHost(domain);
            if (host.Length == 0 || !seen.Add(host))
                continue;

            result.Add(host);
        }

        return result;
    }

    private static string NormalizeHost(string raw)
    {
        var value = raw.Trim();
        if (value.Length == 0)
            return "";

        if (value.StartsWith("http://", StringComparison.OrdinalIgnoreCase))
            value = value["http://".Length..];
        else if (value.StartsWith("https://", StringComparison.OrdinalIgnoreCase))
            value = value["https://".Length..];

        var slash = value.IndexOfAny(['/', '?', '#']);
        if (slash >= 0)
            value = value[..slash];

        var colon = value.IndexOf(':');
        if (colon >= 0)
            value = value[..colon];

        return value.Trim().TrimEnd('.');
    }

    private static bool IsPlaceholderOnly(IReadOnlyList<string> domains) =>
        domains.Count == 0 ||
        domains.All(d => string.Equals(d, PlaceholderDomain, StringComparison.OrdinalIgnoreCase));

    private static string? FindBundledMainListPath()
    {
        var baseDir = AppContext.BaseDirectory.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        var candidates = new[]
        {
            Path.Combine(baseDir, "flowseal", "lists", "list-general.txt"),
            Path.GetFullPath(Path.Combine(baseDir, "..", "flowseal", "lists", "list-general.txt")),
            Path.GetFullPath(Path.Combine(baseDir, "..", "..", "..", "flowseal", "lists", "list-general.txt")),
        };

        foreach (var path in candidates)
        {
            if (File.Exists(path) && new FileInfo(path).Length >= MainListMinBytes)
                return path;
        }

        return null;
    }
}
