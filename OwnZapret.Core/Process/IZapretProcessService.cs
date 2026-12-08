using OwnZapret.Core.Models;

namespace OwnZapret.Core.Process;

public interface IZapretProcessService
{
    event Action<ZapretState>? StateChanged;

    ZapretState State { get; }

    string? LastError { get; }

    string? ActiveProfileFileName { get; }

    Task StartAsync(
        ZapretProfile profile,
        bool elevate,
        CancellationToken ct = default,
        bool quickMode = false,
        bool benchmarkMode = false);

    Task StopAsync(
        CancellationToken ct = default,
        bool quickMode = false,
        bool benchmarkMode = false);

    Task RestartAsync(
        ZapretProfile profile,
        bool elevate,
        CancellationToken ct = default,
        bool quickMode = true);

    bool IsActive { get; }

    bool LastExitWasUnexpected { get; }
}
