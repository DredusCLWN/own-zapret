using System.Diagnostics;
using OwnZapret.Core.Paths;
using SysProcess = System.Diagnostics.Process;

namespace OwnZapret.Core.Profiles;

public static class FlowsealEnvironment
{
    private static int _tcpTimestampsState = -1;
    private static string? _gameFilterFlagPath;
    private static long _gameFilterWriteTicks;
    private static (string Tcp, string Udp) _gameFilterPorts = ("12", "12");

    public static void Prepare(AppPaths paths)
    {
        Directory.CreateDirectory(paths.ListsDir);
        EnsureUserListFiles(paths.ListsDir);
        _ = TryEnableTcpTimestamps();
    }

    public static (string Tcp, string Udp) GetGameFilterPorts(AppPaths paths)
    {
        var flagFile = Path.Combine(paths.UtilsDir, "game_filter.enabled");
        if (!File.Exists(flagFile))
            return ("12", "12");

        var writeTicks = File.GetLastWriteTimeUtc(flagFile).Ticks;
        if (string.Equals(_gameFilterFlagPath, flagFile, StringComparison.OrdinalIgnoreCase) &&
            _gameFilterWriteTicks == writeTicks)
        {
            return _gameFilterPorts;
        }

        var mode = File.ReadAllText(flagFile).Trim();
        _gameFilterPorts = mode.ToLowerInvariant() switch
        {
            "all" => ("1024-65535", "1024-65535"),
            "tcp" => ("1024-65535", "12"),
            _ => ("12", "1024-65535")
        };
        _gameFilterFlagPath = flagFile;
        _gameFilterWriteTicks = writeTicks;
        return _gameFilterPorts;
    }

    public static string ExpandVariables(string text, AppPaths paths)
    {
        var (gameTcp, gameUdp) = GetGameFilterPorts(paths);
        var bin = paths.BinDir.TrimEnd('\\', '/') + Path.DirectorySeparatorChar;
        var lists = paths.ListsDir.TrimEnd('\\', '/') + Path.DirectorySeparatorChar;

        return text
            .Replace("%BIN%", bin, StringComparison.OrdinalIgnoreCase)
            .Replace("%LISTS%", lists, StringComparison.OrdinalIgnoreCase)
            .Replace("%GameFilterTCP%", gameTcp, StringComparison.OrdinalIgnoreCase)
            .Replace("%GameFilterUDP%", gameUdp, StringComparison.OrdinalIgnoreCase)
            .Replace("%GameFilter%", "1024-65535", StringComparison.OrdinalIgnoreCase);
    }

    private static void EnsureUserListFiles(string listsDir)
    {
        var ipsetExcludeUser = Path.Combine(listsDir, "ipset-exclude-user.txt");
        if (!File.Exists(ipsetExcludeUser))
            File.WriteAllText(ipsetExcludeUser, "203.0.113.113/32");

        var listGeneralUser = Path.Combine(listsDir, "list-general-user.txt");
        if (!File.Exists(listGeneralUser))
            File.WriteAllText(listGeneralUser, "# Never leave this file empty\r\ndomain.example.abc\r\n");

        var listExcludeUser = Path.Combine(listsDir, "list-exclude-user.txt");
        if (!File.Exists(listExcludeUser))
            File.WriteAllText(listExcludeUser, "domain.example.abc\r\n");
    }

    private static bool TryEnableTcpTimestamps()
    {
        if (_tcpTimestampsState == 1)
            return true;

        if (_tcpTimestampsState == 0)
            return false;

        try
        {
            using var check = SysProcess.Start(new ProcessStartInfo
            {
                FileName = "netsh",
                Arguments = "interface tcp show global",
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardOutput = true
            });

            if (check is null)
            {
                _tcpTimestampsState = 0;
                return false;
            }

            var output = check.StandardOutput.ReadToEnd();
            check.WaitForExit(5000);

            if (output.Contains("enabled", StringComparison.OrdinalIgnoreCase))
            {
                _tcpTimestampsState = 1;
                return true;
            }
        }
        catch
        {
            _tcpTimestampsState = 0;
            return false;
        }

        try
        {
            using var set = SysProcess.Start(new ProcessStartInfo
            {
                FileName = "netsh",
                Arguments = "interface tcp set global timestamps=enabled",
                UseShellExecute = false,
                CreateNoWindow = true
            });

            set?.WaitForExit(5000);
            _tcpTimestampsState = 1;
            return true;
        }
        catch
        {
            _tcpTimestampsState = 0;
            return false;
        }
    }
}
