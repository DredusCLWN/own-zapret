using System.Collections.Concurrent;
using System.Text;

namespace OwnZapret.Core.Profiles;

public static class BatProfileParser
{
    private static readonly ConcurrentDictionary<string, (long WriteTicks, string Invocation)> InvocationCache = new();

    public static void InvalidateCache(string batPath) =>
        InvocationCache.TryRemove(batPath, out _);

    public static string ExtractWinwsCommandLine(string batPath) =>
        ExtractWinwsInvocation(batPath);

    public static string ExtractWinwsArguments(string batPath)
    {
        var invocation = ExtractWinwsInvocation(batPath);
        var exeIndex = invocation.IndexOf("winws.exe", StringComparison.OrdinalIgnoreCase);
        if (exeIndex < 0)
            throw new InvalidOperationException($"winws.exe not found in {batPath}");

        var afterExe = invocation[(exeIndex + "winws.exe".Length)..].TrimStart();
        if (afterExe.StartsWith('"'))
            afterExe = afterExe[1..].TrimStart();

        return afterExe.Trim();
    }

    public static string ExtractWinwsInvocation(string batPath)
    {
        var writeTicks = File.GetLastWriteTimeUtc(batPath).Ticks;
        if (InvocationCache.TryGetValue(batPath, out var cached) && cached.WriteTicks == writeTicks)
            return cached.Invocation;

        var lines = File.ReadAllLines(batPath);
        var startIndex = -1;

        for (var i = 0; i < lines.Length; i++)
        {
            if (lines[i].Contains("winws.exe", StringComparison.OrdinalIgnoreCase))
            {
                startIndex = i;
                break;
            }
        }

        if (startIndex < 0)
            throw new InvalidOperationException($"winws.exe not found in {batPath}");

        var builder = new StringBuilder();
        for (var i = startIndex; i < lines.Length; i++)
        {
            var line = lines[i].TrimEnd();
            var continues = line.EndsWith('^');
            if (continues)
                line = line[..^1].TrimEnd();

            if (builder.Length == 0)
                line = StripStartPrefix(line);
            else if (builder.Length > 0)
                builder.Append(' ');

            builder.Append(line.Trim());
            if (!continues)
                break;
        }

        var invocation = builder.ToString();
        InvocationCache[batPath] = (writeTicks, invocation);
        return invocation;
    }

    private static string StripStartPrefix(string line)
    {
        var winwsIndex = line.IndexOf("winws.exe", StringComparison.OrdinalIgnoreCase);
        if (winwsIndex < 0)
            return line.Trim();

        return line[winwsIndex..].Trim();
    }
}
