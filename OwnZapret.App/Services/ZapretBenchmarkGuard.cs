namespace OwnZapret.App.Services;

public enum ZapretBenchmarkOperation
{
    None = 0,
    StrategyTest = 1,
    FixAccess = 2
}

public sealed class ZapretBenchmarkGuard
{
    private int _active;

    public event Action? StateChanged;

    public ZapretBenchmarkOperation Active =>
        (ZapretBenchmarkOperation)Volatile.Read(ref _active);

    public bool IsBusy => Active != ZapretBenchmarkOperation.None;

    public bool TryEnter(ZapretBenchmarkOperation operation)
    {
        if (Interlocked.CompareExchange(ref _active, (int)operation, (int)ZapretBenchmarkOperation.None) !=
            (int)ZapretBenchmarkOperation.None)
        {
            return false;
        }

        StateChanged?.Invoke();
        return true;
    }

    public void Exit(ZapretBenchmarkOperation operation)
    {
        if (Interlocked.CompareExchange(ref _active, (int)ZapretBenchmarkOperation.None, (int)operation) ==
            (int)operation)
        {
            StateChanged?.Invoke();
        }
    }
}
