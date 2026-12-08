using System.IO.Compression;
using System.Text.Json;
using System.Text.Json.Serialization;
using OwnZapret.Core.Paths;
using OwnZapret.Core.Security;

namespace OwnZapret.Core.Update;

public sealed class FlowsealReleaseClient
{
  public const string LatestReleaseUrl =
    "https://api.github.com/repos/flowseal/zapret-discord-youtube/releases/latest";

  private static readonly Lazy<HttpClient> Http = new(CreateHttpClient);

  private static readonly TimeSpan RequestTimeout = TimeSpan.FromSeconds(25);

  private static HttpClient CreateHttpClient()
  {
    var client = new HttpClient
    {
      Timeout = RequestTimeout
    };
    client.DefaultRequestHeaders.TryAddWithoutValidation("User-Agent", "OwnZapret/1.0");
    client.DefaultRequestHeaders.TryAddWithoutValidation("Accept", "application/vnd.github+json");
    return client;
  }

  public async Task<string> GetLatestVersionTagAsync(CancellationToken ct = default)
  {
    var release = await FetchLatestReleaseAsync(ct).ConfigureAwait(false);
    return release.TagName;
  }

  public async Task<string> DownloadAndMergeAsync(
    AppPaths paths,
    IReadOnlyCollection<string> preserveBatFileNames,
    CancellationToken ct = default)
  {
    paths.EnsureCreated();

    var release = await FetchLatestReleaseAsync(ct).ConfigureAwait(false);
    var zipAsset = release.Assets.FirstOrDefault(a =>
      a.Name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase))
      ?? throw new InvalidOperationException(
        $"No .zip asset found in flowseal release {release.TagName}.");

    var tempRoot = Path.Combine(Path.GetTempPath(), "OwnZapret", Guid.NewGuid().ToString("N"));
    var zipPath = Path.Combine(tempRoot, zipAsset.Name);
    var extractDir = Path.Combine(tempRoot, "extract");

    try
    {
      Directory.CreateDirectory(tempRoot);

      await DownloadAssetAsync(zipAsset.BrowserDownloadUrl, zipPath, ct).ConfigureAwait(false);
      DownloadGuards.EnsureMinimumSize(zipPath, 50_000, "flowseal.zip");
      SafeArchive.ExtractZip(zipPath, extractDir);

      var zapretRoot = FindZapretRoot(extractDir);
      MergeRelease(zapretRoot, paths, preserveBatFileNames);

      return release.TagName;
    }
    finally
    {
      try
      {
        if (Directory.Exists(tempRoot))
          Directory.Delete(tempRoot, recursive: true);
      }
      catch
      {
        // Best-effort temp cleanup.
      }
    }
  }

  private static async Task<GitHubRelease> FetchLatestReleaseAsync(CancellationToken ct)
  {
    using var response = await Http.Value.GetAsync(LatestReleaseUrl, ct).ConfigureAwait(false);
    response.EnsureSuccessStatusCode();

    await using var stream = await response.Content.ReadAsStreamAsync(ct).ConfigureAwait(false);
    var release = await JsonSerializer.DeserializeAsync<GitHubRelease>(stream, cancellationToken: ct)
      .ConfigureAwait(false);

    return release ?? throw new InvalidOperationException("GitHub release response was empty.");
  }

  private static async Task DownloadAssetAsync(string url, string destinationPath, CancellationToken ct)
  {
    DownloadGuards.EnsureTrustedGitHubUrl(url);

    using var response = await Http.Value.GetAsync(url, HttpCompletionOption.ResponseHeadersRead, ct)
      .ConfigureAwait(false);
    response.EnsureSuccessStatusCode();

    await using var source = await response.Content.ReadAsStreamAsync(ct).ConfigureAwait(false);
    await using var destination = File.Create(destinationPath);
    await source.CopyToAsync(destination, ct).ConfigureAwait(false);
    await destination.FlushAsync(ct).ConfigureAwait(false);
  }

  private static string FindZapretRoot(string extractDir)
  {
    if (Directory.Exists(Path.Combine(extractDir, "bin")))
      return extractDir;

    foreach (var subdir in Directory.GetDirectories(extractDir))
    {
      if (Directory.Exists(Path.Combine(subdir, "bin")))
        return subdir;
    }

    throw new InvalidOperationException("Could not find zapret root (bin/) in release archive.");
  }

  private static void MergeRelease(
    string sourceRoot,
    AppPaths paths,
    IReadOnlyCollection<string> preserveBatFileNames)
  {
    var preserve = preserveBatFileNames.ToHashSet(StringComparer.OrdinalIgnoreCase);
    Directory.CreateDirectory(paths.ZapretDir);

    MergeDirectory(
      Path.Combine(sourceRoot, "bin"),
      paths.BinDir);

    MergeDirectory(
      Path.Combine(sourceRoot, "lists"),
      paths.ListsDir);

    foreach (var sourceFile in Directory.EnumerateFiles(sourceRoot))
    {
      var fileName = Path.GetFileName(sourceFile);
      if (fileName.StartsWith("general", StringComparison.OrdinalIgnoreCase) &&
          fileName.EndsWith(".bat", StringComparison.OrdinalIgnoreCase))
        continue;

      File.Copy(sourceFile, Path.Combine(paths.ZapretDir, fileName), overwrite: true);
    }

    foreach (var sourceDir in Directory.EnumerateDirectories(sourceRoot))
    {
      var dirName = Path.GetFileName(sourceDir);
      if (dirName.Equals("bin", StringComparison.OrdinalIgnoreCase) ||
          dirName.Equals("lists", StringComparison.OrdinalIgnoreCase))
        continue;

      MergeDirectory(sourceDir, Path.Combine(paths.ZapretDir, dirName));
    }

    foreach (var sourceBat in Directory.EnumerateFiles(sourceRoot, "general*.bat"))
    {
      var fileName = Path.GetFileName(sourceBat);
      if (preserve.Contains(fileName))
        continue;

      File.Copy(sourceBat, Path.Combine(paths.ZapretDir, fileName), overwrite: true);
    }
  }

  private static void MergeDirectory(string sourceDir, string destinationDir)
  {
    if (!Directory.Exists(sourceDir))
      throw new DirectoryNotFoundException($"Expected directory not found in release: {sourceDir}");

    Directory.CreateDirectory(destinationDir);

    foreach (var file in Directory.EnumerateFiles(sourceDir))
    {
      var fileName = Path.GetFileName(file);
      var destinationPath = SafeArchive.EnsureSubPath(destinationDir, fileName);
      if (ShouldPreserveExistingListFile(destinationDir, fileName, destinationPath))
        continue;

      File.Copy(file, destinationPath, overwrite: true);
    }

    foreach (var subdir in Directory.EnumerateDirectories(sourceDir))
    {
      var dirName = Path.GetFileName(subdir);
      var destinationSubdir = SafeArchive.EnsureSubPath(destinationDir, dirName);
      MergeDirectory(subdir, destinationSubdir);
    }
  }

  private static bool ShouldPreserveExistingListFile(
    string destinationDir,
    string fileName,
    string destinationPath)
  {
    if (!string.Equals(Path.GetFileName(destinationDir.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar)), "lists", StringComparison.OrdinalIgnoreCase))
      return false;

    if (!File.Exists(destinationPath))
      return false;

    return fileName.Equals("list-general.txt", StringComparison.OrdinalIgnoreCase)
           || fileName.Equals("list-general-user.txt", StringComparison.OrdinalIgnoreCase);
  }

  private sealed class GitHubRelease
  {
    [JsonPropertyName("tag_name")]
    public string TagName { get; set; } = "";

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
