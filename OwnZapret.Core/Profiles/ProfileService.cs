using OwnZapret.Core.Configuration;
using OwnZapret.Core.Models;
using OwnZapret.Core.Paths;

namespace OwnZapret.Core.Profiles;

public sealed class ProfileService : IProfileService
{
    private readonly AppPaths _paths;
    private readonly ConfigStore _configStore;

    public ProfileService(AppPaths paths, ConfigStore configStore)
    {
        _paths = paths;
        _configStore = configStore;
    }

    public async Task<IReadOnlyList<ZapretProfile>> DiscoverProfilesAsync(CancellationToken ct = default)
    {
        if (!Directory.Exists(_paths.ZapretDir))
            return [];

        var config = await _configStore.LoadAsync().ConfigureAwait(false);
        ct.ThrowIfCancellationRequested();
        return BuildProfileList(config);
    }

    public IReadOnlyList<ZapretProfile> DiscoverProfiles() =>
        DiscoverProfilesAsync().GetAwaiter().GetResult();

    private IReadOnlyList<ZapretProfile> BuildProfileList(AppConfig config)
    {
        var userSet = config.UserGeneratedBats.ToHashSet(StringComparer.OrdinalIgnoreCase);

        return Directory.GetFiles(_paths.ZapretDir, "*.bat")
            .Where(f => !string.Equals(Path.GetFileName(f), "service.bat", StringComparison.OrdinalIgnoreCase))
            .Where(f => Path.GetFileName(f).StartsWith("general", StringComparison.OrdinalIgnoreCase)
                     || userSet.Contains(Path.GetFileName(f)))
            .Select(f => new ZapretProfile
            {
                FileName = Path.GetFileName(f),
                FullPath = f,
                IsUserGenerated = userSet.Contains(Path.GetFileName(f))
            })
            .OrderBy(p => p.FileName)
            .ToList();
    }

    public string GetWinwsCommandLine(ZapretProfile profile) =>
        BatProfileParser.ExtractWinwsCommandLine(profile.FullPath);

    public async void RegisterUserGenerated(string fileName)
    {
        var config = await _configStore.LoadAsync();
        if (!config.UserGeneratedBats.Contains(fileName, StringComparer.OrdinalIgnoreCase))
        {
            config.UserGeneratedBats.Add(fileName);
            await _configStore.SaveAsync(config);
        }
    }
}
