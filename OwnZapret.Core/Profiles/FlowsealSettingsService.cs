using OwnZapret.Core.Paths;

namespace OwnZapret.Core.Profiles;

public enum GameFilterMode
{
    Disabled,
    All,
    Tcp,
    Udp
}

public sealed class FlowsealSettingsService
{
    private readonly AppPaths _paths;

    public FlowsealSettingsService(AppPaths paths) => _paths = paths;

    public string GameFilterFlagPath => Path.Combine(_paths.UtilsDir, "game_filter.enabled");

    public string AutoUpdateFlagPath => Path.Combine(_paths.UtilsDir, "check_updates.enabled");

    public GameFilterMode GetGameFilterMode()
    {
        if (!File.Exists(GameFilterFlagPath))
            return GameFilterMode.Disabled;

        var mode = File.ReadAllText(GameFilterFlagPath).Trim();
        return mode.ToLowerInvariant() switch
        {
            "all" => GameFilterMode.All,
            "tcp" => GameFilterMode.Tcp,
            "udp" => GameFilterMode.Udp,
            _ => GameFilterMode.Udp
        };
    }

    public bool IsGameModeEnabled => GetGameFilterMode() != GameFilterMode.Disabled;

    public void SetGameModeEnabled(bool enabled)
    {
        Directory.CreateDirectory(_paths.UtilsDir);
        if (!enabled)
        {
            if (File.Exists(GameFilterFlagPath))
                File.Delete(GameFilterFlagPath);
            return;
        }

        if (GetGameFilterMode() == GameFilterMode.Disabled)
            File.WriteAllText(GameFilterFlagPath, "udp");
    }

    public bool IsAutoUpdateCheckEnabled =>
        File.Exists(AutoUpdateFlagPath);

    public void SetAutoUpdateCheckEnabled(bool enabled)
    {
        Directory.CreateDirectory(_paths.UtilsDir);
        if (enabled)
            File.WriteAllText(AutoUpdateFlagPath, "ENABLED");
        else if (File.Exists(AutoUpdateFlagPath))
            File.Delete(AutoUpdateFlagPath);
    }

    public void SyncFromConfig(Models.AppConfig config)
    {
        SetGameModeEnabled(config.GameModeEnabled);
        SetAutoUpdateCheckEnabled(config.FlowsealAutoUpdateCheck);
    }

    public void LoadIntoConfig(Models.AppConfig config)
    {
        config.GameModeEnabled = IsGameModeEnabled;
        config.FlowsealAutoUpdateCheck = IsAutoUpdateCheckEnabled;
    }
}
