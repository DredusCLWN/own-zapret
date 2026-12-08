namespace OwnZapret.Core.Models;

public sealed class AppConfig
{
    public string SelectedProfile { get; set; } = "general.bat";
    public string? LastFlowsealVersion { get; set; }
    public string? LastAppVersion { get; set; }
    public string? SkippedAppVersion { get; set; }
    public string? AppGitHubRepo { get; set; }
    public List<string> UserGeneratedBats { get; set; } = [];
    public bool GameModeEnabled { get; set; }
    public bool FlowsealAutoUpdateCheck { get; set; } = true;
    public bool UseExtendedTestTargets { get; set; } = true;
    public bool WinwsWatchdogEnabled { get; set; } = true;
    public bool WinwsAutoRestart { get; set; } = true;
    public List<PingTarget> PingTargets { get; set; } =
    [
        new() { Name = "Discord", Host = "discord.com", Port = 443 },
        new() { Name = "YouTube", Host = "youtube.com", Port = 443 },
        new() { Name = "Google", Host = "google.com", Port = 443 },
        new() { Name = "SoundCloud", Host = "soundcloud.com", Port = 443 },
        new() { Name = "Aboba Net", Host = "main.aboba-net.pages.dev", Port = 443 },
    ];
}
