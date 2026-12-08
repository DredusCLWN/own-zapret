using SysProcess = System.Diagnostics.Process;

namespace OwnZapret.Core.Process;

internal static class WinwsProcessProbe
{
    private static int _cachedPid = -1;
    private static int _benchmarkDepth;
    private static long _lastFullScanMs;
    private const int FullScanIntervalMs = 200;
    private const int BenchmarkScanIntervalMs = 600;

    public static void EnterBenchmark() => Interlocked.Increment(ref _benchmarkDepth);

    public static void ExitBenchmark()
    {
        if (_benchmarkDepth > 0)
            Interlocked.Decrement(ref _benchmarkDepth);
    }

    private static bool InBenchmark => Volatile.Read(ref _benchmarkDepth) > 0;

    public static void Clear() => _cachedPid = -1;

    public static void RefreshFromRunningProcess()
    {
        foreach (var process in SysProcess.GetProcessesByName("winws"))
        {
            try
            {
                if (!process.HasExited)
                {
                    _cachedPid = process.Id;
                    return;
                }
            }
            catch
            {
                return;
            }
            finally
            {
                process.Dispose();
            }
        }

        _cachedPid = -1;
    }

    public static bool IsRunning(bool allowFullScan = true)
    {
        if (TryPid(_cachedPid))
            return true;

        if (!allowFullScan)
            return false;

        var now = Environment.TickCount64;
        var interval = InBenchmark ? BenchmarkScanIntervalMs : FullScanIntervalMs;
        if (now - _lastFullScanMs < interval)
            return false;

        _lastFullScanMs = now;
        RefreshFromRunningProcess();
        return _cachedPid > 0;
    }

    private static bool TryPid(int pid)
    {
        if (pid <= 0)
            return false;

        try
        {
            using var process = SysProcess.GetProcessById(pid);
            if (!process.HasExited && process.ProcessName.Equals("winws", StringComparison.OrdinalIgnoreCase))
                return true;
        }
        catch
        {
            // Process exited or access denied.
        }

        _cachedPid = -1;
        return false;
    }
}
