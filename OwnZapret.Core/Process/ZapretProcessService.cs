using System.ComponentModel;
using System.Diagnostics;
using OwnZapret.Core.Models;
using OwnZapret.Core.Paths;
using OwnZapret.Core.Profiles;
using SysProcess = System.Diagnostics.Process;

namespace OwnZapret.Core.Process;

public sealed class ZapretProcessService : IZapretProcessService, IDisposable
{
    private readonly AppPaths _paths;
    private readonly SemaphoreSlim _gate = new(1, 1);
    private CancellationTokenSource? _monitorCts;
    private string? _activeProfileFileName;

    public ZapretProcessService(AppPaths paths, IProfileService profileService)
    {
        _ = profileService;
        _paths = paths;
    }

    public event Action<ZapretState>? StateChanged;

    public ZapretState State { get; private set; } = ZapretState.Stopped;

    public string? LastError { get; private set; }

    public string? ActiveProfileFileName => _activeProfileFileName;

    public bool IsActive => State == ZapretState.Active;

    public bool LastExitWasUnexpected { get; private set; }

    public async Task StartAsync(
        ZapretProfile profile,
        bool elevate,
        CancellationToken ct = default,
        bool quickMode = false,
        bool benchmarkMode = false)
    {
        await _gate.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            if (State == ZapretState.Active &&
                string.Equals(_activeProfileFileName, profile.FileName, StringComparison.OrdinalIgnoreCase))
            {
                return;
            }

            if (State is ZapretState.Active or ZapretState.Starting or ZapretState.Error ||
                IsWinwsRunning())
            {
                await StopCoreAsync(ct, quickMode, benchmarkMode).ConfigureAwait(false);
                await WaitUntilWinwsGoneAsync(ct, quickMode, benchmarkMode).ConfigureAwait(false);
                if (!quickMode && !benchmarkMode)
                    await Task.Delay(450, ct).ConfigureAwait(false);
            }

            LastError = null;
            LastExitWasUnexpected = false;
            SetState(ZapretState.Starting);
            StopMonitoring();

            if (!File.Exists(profile.FullPath))
            {
                LastError = "Файл профиля не найден.";
                SetState(ZapretState.Error);
                return;
            }

            var winwsPath = Path.Combine(_paths.BinDir, "winws.exe");
            if (!File.Exists(winwsPath))
            {
                LastError = "winws.exe не найден. Загрузите flowseal (Настройки → Проверить обновления).";
                SetState(ZapretState.Error);
                return;
            }

            var plan = WinwsLauncher.Build(_paths, profile.FullPath);
            var started = await TryStartWinwsAsync(plan, profile, elevate, ct, quickMode, benchmarkMode)
                .ConfigureAwait(false);

            if (!started && !quickMode && !benchmarkMode)
            {
                await StopCoreAsync(ct, quickMode: false, benchmarkMode: false).ConfigureAwait(false);
                await WaitUntilWinwsGoneAsync(ct, quickMode: false, benchmarkMode: false).ConfigureAwait(false);
                await Task.Delay(600, ct).ConfigureAwait(false);
                started = await TryStartWinwsAsync(plan, profile, elevate, ct, quickMode: false, benchmarkMode: false)
                    .ConfigureAwait(false);
            }

            if (!started)
            {
                LastError = ProcessElevation.IsRunningAsAdmin()
                    ? "Не удалось запустить профиль. Подождите секунду и попробуйте снова."
                    : "Перезапустите через Start-OwnZapret.bat.";
                SetState(ZapretState.Error);
            }
        }
        catch (OperationCanceledException)
        {
            await StopCoreAsync(CancellationToken.None, quickMode, benchmarkMode).ConfigureAwait(false);
            throw;
        }
        catch (Exception ex) when (IsAccessDenied(ex))
        {
            LastError = ProcessElevation.IsRunningAsAdmin()
                ? "Отказано в доступе. Закройте лишние экземпляры winws."
                : "Нужны права администратора. Start-OwnZapret.bat.";
            SetState(ZapretState.Error);
        }
        catch (Exception ex)
        {
            LastError = ex.Message;
            SetState(ZapretState.Error);
        }
        finally
        {
            _gate.Release();
        }
    }

    public async Task StopAsync(
        CancellationToken ct = default,
        bool quickMode = false,
        bool benchmarkMode = false)
    {
        await _gate.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            await StopCoreAsync(ct, quickMode, benchmarkMode).ConfigureAwait(false);
        }
        finally
        {
            _gate.Release();
        }
    }

    public async Task RestartAsync(
        ZapretProfile profile,
        bool elevate,
        CancellationToken ct = default,
        bool quickMode = true)
    {
        await _gate.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            LastExitWasUnexpected = false;

            if (IsWinwsRunning() || State is ZapretState.Active or ZapretState.Starting or ZapretState.Error)
            {
                await StopCoreAsync(ct, quickMode, benchmarkMode: false).ConfigureAwait(false);
                await WaitUntilWinwsGoneAsync(ct, quickMode, benchmarkMode: false).ConfigureAwait(false);
                if (!quickMode)
                    await Task.Delay(450, ct).ConfigureAwait(false);
            }

            LastError = null;
            SetState(ZapretState.Starting);
            StopMonitoring();

            if (!File.Exists(profile.FullPath))
            {
                LastError = "Файл профиля не найден.";
                SetState(ZapretState.Error);
                return;
            }

            var winwsPath = Path.Combine(_paths.BinDir, "winws.exe");
            if (!File.Exists(winwsPath))
            {
                LastError = "winws.exe не найден. Загрузите flowseal (Настройки → Проверить обновления).";
                SetState(ZapretState.Error);
                return;
            }

            var plan = WinwsLauncher.Build(_paths, profile.FullPath);
            var started = await TryStartWinwsAsync(plan, profile, elevate, ct, quickMode, benchmarkMode: false)
                .ConfigureAwait(false);

            if (!started && !quickMode)
            {
                await StopCoreAsync(ct, quickMode: false, benchmarkMode: false).ConfigureAwait(false);
                await WaitUntilWinwsGoneAsync(ct, quickMode: false, benchmarkMode: false).ConfigureAwait(false);
                await Task.Delay(600, ct).ConfigureAwait(false);
                started = await TryStartWinwsAsync(plan, profile, elevate, ct, quickMode: false, benchmarkMode: false)
                    .ConfigureAwait(false);
            }

            if (!started)
            {
                LastError = ProcessElevation.IsRunningAsAdmin()
                    ? "Не удалось перезапустить профиль. Подождите секунду и попробуйте снова."
                    : "Перезапустите через Start-OwnZapret.bat.";
                SetState(ZapretState.Error);
            }
        }
        catch (OperationCanceledException)
        {
            await StopCoreAsync(CancellationToken.None, quickMode, benchmarkMode: false).ConfigureAwait(false);
            throw;
        }
        catch (Exception ex) when (IsAccessDenied(ex))
        {
            LastError = ProcessElevation.IsRunningAsAdmin()
                ? "Отказано в доступе. Закройте лишние экземпляры winws."
                : "Нужны права администратора. Start-OwnZapret.bat.";
            SetState(ZapretState.Error);
        }
        catch (Exception ex)
        {
            LastError = ex.Message;
            SetState(ZapretState.Error);
        }
        finally
        {
            _gate.Release();
        }
    }

    public void Dispose()
    {
        StopMonitoring();
        KillAllWinws();
        _activeProfileFileName = null;
        _gate.Dispose();
    }

    private async Task<bool> TryStartWinwsAsync(
        WinwsLaunchPlan plan,
        ZapretProfile profile,
        bool elevate,
        CancellationToken ct,
        bool quickMode,
        bool benchmarkMode)
    {
        try
        {
            await LaunchWinwsHiddenAsync(plan, elevate, ct, benchmarkMode).ConfigureAwait(false);

            if (!await WaitForStableWinwsAsync(ct, quickMode, benchmarkMode).ConfigureAwait(false))
                return false;

            WinwsProcessProbe.RefreshFromRunningProcess();
            _activeProfileFileName = profile.FileName;
            SetState(ZapretState.Active);
            if (!benchmarkMode)
                StartMonitoring();
            return true;
        }
        catch (Exception ex) when (!IsAccessDenied(ex))
        {
            LastError = ex.Message;
            return false;
        }
    }

    private async Task StopCoreAsync(CancellationToken ct, bool quickMode, bool benchmarkMode)
    {
        if (State is ZapretState.Stopped && !IsWinwsRunning())
        {
            _activeProfileFileName = null;
            return;
        }

        SetState(ZapretState.Stopping);
        StopMonitoring();
        LastExitWasUnexpected = false;
        await EnsureWinwsStoppedAsync(ct, quickMode, benchmarkMode).ConfigureAwait(false);
        _activeProfileFileName = null;
        SetState(ZapretState.Stopped);
    }

    private async Task LaunchWinwsHiddenAsync(
        WinwsLaunchPlan plan,
        bool elevate,
        CancellationToken ct,
        bool benchmarkMode)
    {
        var launchElevated = elevate && !ProcessElevation.IsRunningAsAdmin();

        if (launchElevated)
        {
            HiddenProcessRunner.StartHiddenElevated(plan.ExePath, plan.Arguments, plan.WorkingDirectory);
            await Task.Delay(benchmarkMode ? 250 : 500, ct).ConfigureAwait(false);
            return;
        }

        using var process = HiddenProcessRunner.StartHidden(
            plan.ExePath,
            plan.Arguments,
            plan.WorkingDirectory);

        var pollMs = benchmarkMode ? 50 : 100;
        var maxAttempts = benchmarkMode ? 14 : 30;

        for (var attempt = 0; attempt < maxAttempts; attempt++)
        {
            ct.ThrowIfCancellationRequested();

            if (IsWinwsRunning())
                return;

            if (process.HasExited)
            {
                if (IsWinwsRunning())
                    return;

                throw new InvalidOperationException(
                    $"winws.exe завершился сразу (код {process.ExitCode}).");
            }

            await Task.Delay(pollMs, ct).ConfigureAwait(false);
        }

        if (IsWinwsRunning() || !process.HasExited)
            return;

        throw new InvalidOperationException("winws.exe не запустился.");
    }

    private static (int RequiredStableMs, int PollMs, int MaxAttempts) GetStabilityTiming(
        bool quickMode,
        bool benchmarkMode)
    {
        if (benchmarkMode)
            return (120, 40, 6);

        if (quickMode)
            return (280, 75, 12);

        return (1200, 200, 35);
    }

    private async Task<bool> WaitForStableWinwsAsync(
        CancellationToken ct,
        bool quickMode,
        bool benchmarkMode)
    {
        var (requiredStableMs, pollMs, maxAttempts) = GetStabilityTiming(quickMode, benchmarkMode);
        var stableMs = 0;

        for (var attempt = 0; attempt < maxAttempts; attempt++)
        {
            ct.ThrowIfCancellationRequested();

            if (IsWinwsRunning())
            {
                stableMs += pollMs;
                if (stableMs >= requiredStableMs)
                    return true;
            }
            else
            {
                stableMs = 0;
            }

            await Task.Delay(pollMs, ct).ConfigureAwait(false);
        }

        return IsWinwsRunning();
    }

    private async Task WaitUntilWinwsGoneAsync(
        CancellationToken ct,
        bool quickMode,
        bool benchmarkMode)
    {
        var maxMs = benchmarkMode ? 500 : quickMode ? 1500 : 5000;
        var pollMs = benchmarkMode ? 50 : 100;
        var killEveryMs = benchmarkMode ? 150 : 400;
        var elapsed = 0;

        while (elapsed < maxMs)
        {
            ct.ThrowIfCancellationRequested();

            if (!IsWinwsRunning())
                return;

            if (elapsed > 0 && elapsed % killEveryMs == 0)
                KillAllWinws();

            await Task.Delay(pollMs, ct).ConfigureAwait(false);
            elapsed += pollMs;
        }

        KillAllWinws();
    }

    private void StartMonitoring()
    {
        StopMonitoring();
        _monitorCts = new CancellationTokenSource();
        var token = _monitorCts.Token;

        _ = Task.Run(async () =>
        {
            var missingPolls = 0;

            while (!token.IsCancellationRequested)
            {
                try
                {
                    await Task.Delay(1000, token).ConfigureAwait(false);
                }
                catch (OperationCanceledException)
                {
                    break;
                }

                if (State is not ZapretState.Active)
                    break;

                if (IsWinwsRunning())
                {
                    missingPolls = 0;
                    continue;
                }

                missingPolls++;
                if (missingPolls >= 2)
                {
                    LastError = "winws неожиданно завершился.";
                    LastExitWasUnexpected = true;
                    SetState(ZapretState.Stopped);
                    break;
                }
            }
        }, token);
    }

    private void StopMonitoring()
    {
        _monitorCts?.Cancel();
        _monitorCts?.Dispose();
        _monitorCts = null;
    }

    private static bool IsWinwsRunning() => WinwsProcessProbe.IsRunning();

    private static void KillAllWinws()
    {
        WinwsProcessProbe.Clear();
        foreach (var process in SysProcess.GetProcessesByName("winws"))
        {
            try
            {
                if (!process.HasExited)
                    process.Kill(entireProcessTree: true);
            }
            catch
            {
                // Best-effort.
            }
            finally
            {
                process.Dispose();
            }
        }
    }

    private async Task EnsureWinwsStoppedAsync(
        CancellationToken ct,
        bool quickMode,
        bool benchmarkMode)
    {
        KillAllWinws();

        if (!IsWinwsRunning())
            return;

        if (!ProcessElevation.IsRunningAsAdmin())
        {
            HiddenProcessRunner.TryKillWinwsElevated(_paths.ZapretDir);
            var delayMs = benchmarkMode ? 80 : quickMode ? 150 : 600;
            await Task.Delay(delayMs, ct).ConfigureAwait(false);
        }

        KillAllWinws();
    }

    private static bool IsAccessDenied(Exception ex)
    {
        for (Exception? current = ex; current is not null; current = current.InnerException)
        {
            if (current is UnauthorizedAccessException)
                return true;

            if (current is Win32Exception win32 && win32.NativeErrorCode == 5)
                return true;

            if (current.HResult == unchecked((int)0x80070005))
                return true;

            if (current.Message.Contains("access", StringComparison.OrdinalIgnoreCase) ||
                current.Message.Contains("доступ", StringComparison.OrdinalIgnoreCase))
                return true;
        }

        return false;
    }

    private void SetState(ZapretState state)
    {
        if (State == state)
            return;

        State = state;
        StateChanged?.Invoke(state);
    }
}
