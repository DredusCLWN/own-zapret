using System.Reflection;
using System.Text.Json;
using System.Text.Json.Serialization;
using OwnZapret.Core.Security;

namespace OwnZapret.Core.Update;

public sealed class AppUpdateInfo
{
    public required string CurrentVersion { get; init; }

    public required string LatestVersion { get; init; }

    public required string ReleaseNotes { get; init; }

    public required string DownloadUrl { get; init; }

    public bool IsUpdateAvailable =>
        !string.Equals(CurrentVersion, LatestVersion, StringComparison.OrdinalIgnoreCase);
}

public sealed class AppReleaseClient
{
    private static readonly Lazy<HttpClient> Http = new(CreateHttpClient);

    public async Task<AppUpdateInfo?> CheckAsync(string? githubRepo, CancellationToken ct = default)
    {
        if (string.IsNullOrWhiteSpace(githubRepo))
            return null;

        var current = Assembly.GetEntryAssembly()?.GetName().Version?.ToString(3) ?? "0.0.0";
        var url = $"https://api.github.com/repos/{githubRepo.Trim().Trim('/')}/releases/latest";

        using var response = await Http.Value.GetAsync(url, ct).ConfigureAwait(false);
        if (!response.IsSuccessStatusCode)
            return null;

        await using var stream = await response.Content.ReadAsStreamAsync(ct).ConfigureAwait(false);
        var release = await JsonSerializer.DeserializeAsync<GitHubRelease>(stream, JsonOptions, ct)
            .ConfigureAwait(false);

        if (release is null)
            return null;

        var asset = release.Assets.FirstOrDefault(a =>
            a.Name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase));
        if (asset is null)
            return null;

        var latest = release.TagName.TrimStart('v', 'V');
        return new AppUpdateInfo
        {
            CurrentVersion = current,
            LatestVersion = latest,
            ReleaseNotes = release.Body ?? "",
            DownloadUrl = asset.BrowserDownloadUrl
        };
    }

    public async Task<string> DownloadAsync(AppUpdateInfo info, CancellationToken ct = default)
    {
        var tempRoot = Path.Combine(Path.GetTempPath(), "OwnZapret", "app-update", Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(tempRoot);
        var zipPath = Path.Combine(tempRoot, "OwnZapret-update.zip");

        await using (var stream = await Http.Value.GetStreamAsync(info.DownloadUrl, ct).ConfigureAwait(false))
        await using (var file = File.Create(zipPath))
        {
            await stream.CopyToAsync(file, ct).ConfigureAwait(false);
        }

        DownloadGuards.EnsureMinimumSize(zipPath, 100_000, "app-update.zip");
        return zipPath;
    }

    private static HttpClient CreateHttpClient()
    {
        var client = new HttpClient { Timeout = TimeSpan.FromSeconds(30) };
        client.DefaultRequestHeaders.TryAddWithoutValidation("User-Agent", "OwnZapret/1.0");
        client.DefaultRequestHeaders.TryAddWithoutValidation("Accept", "application/vnd.github+json");
        return client;
    }

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true
    };

    private sealed class GitHubRelease
    {
        [JsonPropertyName("tag_name")]
        public string TagName { get; set; } = "";

        [JsonPropertyName("body")]
        public string? Body { get; set; }

        [JsonPropertyName("assets")]
        public List<GitHubAsset> Assets { get; set; } = [];
    }

    private sealed class GitHubAsset
    {
        [JsonPropertyName("name")]
        public string Name { get; set; } = "";

        [JsonPropertyName("browser_download_url")]
        public string BrowserDownloadUrl { get; set; } = "";
    }
}
