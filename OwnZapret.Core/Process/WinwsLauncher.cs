using OwnZapret.Core.Paths;
using OwnZapret.Core.Profiles;

namespace OwnZapret.Core.Process;

public static class WinwsLauncher
{
    public static WinwsLaunchPlan Build(AppPaths paths, string profileBatPath)
    {
        FlowsealEnvironment.Prepare(paths);

        var rawArgs = BatProfileParser.ExtractWinwsArguments(profileBatPath);
        var arguments = FlowsealEnvironment.ExpandVariables(rawArgs, paths);
        var exePath = Path.Combine(paths.BinDir, "winws.exe");

        return new WinwsLaunchPlan(exePath, arguments, paths.BinDir);
    }
}

public sealed record WinwsLaunchPlan(string ExePath, string Arguments, string WorkingDirectory);
