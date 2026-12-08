using System.Text.Json;
using OwnZapret.Core.Models;
using OwnZapret.Core.Paths;

namespace OwnZapret.Core.Configuration;

public sealed class ConfigStore
{
    private readonly string _configFile;
    private static readonly JsonSerializerOptions JsonOptions = new() { WriteIndented = true };

    public ConfigStore(string rootDirectory) =>
        _configFile = Path.Combine(rootDirectory, "config.json");

    public ConfigStore(AppPaths paths) : this(paths.Root) { }

    public async Task<AppConfig> LoadAsync()
    {
        if (!File.Exists(_configFile))
            return new AppConfig();
        await using var stream = File.OpenRead(_configFile);
        var config = await JsonSerializer.DeserializeAsync<AppConfig>(stream) ?? new AppConfig();
        ConfigNormalizer.Apply(config);
        return config;
    }

    public async Task SaveAsync(AppConfig config)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(_configFile)!);
        await using var stream = File.Create(_configFile);
        await JsonSerializer.SerializeAsync(stream, config, JsonOptions);
    }
}
