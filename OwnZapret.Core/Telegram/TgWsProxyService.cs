using System.Diagnostics;
using System.Security.Cryptography;
using System.Text.Json;
using OwnZapret.Core.Paths;
using OwnZapret.Core.Process;
using SysProcess = System.Diagnostics.Process;

namespace OwnZapret.Core.Telegram;

public sealed class TgWsProxyService : ITgWsProxyService, IDisposable
{
    private static readonly string[] ProcessNames =
    [
        "TgWsProxy_engine_windows",
        "TgWsProxy_engine_windows_arm64",
        "TgWsProxy_engine_windows_7_64bit",
        "TgWsProxy_engine_windows_7_32bit",
        "TgWsProxy_engine",
        "TgWsProxy_windows",
        "TgWsProxy_windows_arm64",
        "TgWsProxy_windows_7_64bit",
        "TgWsProxy_windows_7_32bit",
        "TgWsProxy"
    ];

    private readonly AppPaths _paths;
    private readonly SemaphoreSlim _gate = new(1, 1);
    private SysProcess? _process;

    public TgWsProxyService(AppPaths paths)
    {
        _paths = paths;
    }

    public event Action<TgWsProxyState>? StateChanged;

    public TgWsProxyState State { get; private set; } = TgWsProxyState.Stopped;

    public string? LastError { get; private set; }

    public bool IsInstalled => File.Exists(ResolveEngineExePath());

    public Task EnsureInstalledAsync(CancellationToken ct = default)
    {
        ct.ThrowIfCancellationRequested();
        _paths.EnsureCreated();
        Directory.CreateDirectory(_paths.TgWsProxyDir);

        var enginePath = ResolveEngineExePath();
        if (File.Exists(enginePath))
            return Task.CompletedTask;

        if (BundledTgWsProxyBootstrap.TryInstallEngine(enginePath))
            return Task.CompletedTask;

        throw new InvalidOperationException(
            "Не найден консольный движок tg-ws-proxy (без иконки в трее). " +
            "Запустите scripts\\Build-TgWsProxyEngine.ps1 или пересоберите проект.");
    }

    public async Task StartAsync(CancellationToken ct = default)
    {
        await _gate.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            if (State == TgWsProxyState.Active || IsProxyProcessRunning())
            {
                SetState(TgWsProxyState.Active);
                return;
            }

            LastError = null;
            SetState(TgWsProxyState.Starting);

            await EnsureInstalledAsync(ct).ConfigureAwait(false);
            SeedPortableData();

            var exePath = ResolveEngineExePath();
            var arguments = TgWsProxyEngineArguments.Build(_paths.TgWsProxyDataDir);
            _process = HiddenProcessRunner.StartHidden(exePath, arguments, _paths.TgWsProxyDataDir);
            _lastProcessScanMs = 0;

            var listenPort = TryLoadConfig()?.Port ?? 1443;
            if (!await WaitUntilListeningAsync(listenPort, ct).ConfigureAwait(false))
            {
                LastError = "Прокси Telegram не запустился. Проверьте, не занят ли порт 1443.";
                SetState(TgWsProxyState.Error);
                await StopCoreAsync().ConfigureAwait(false);
                return;
            }

            SetState(TgWsProxyState.Active);
        }
        catch (Exception ex)
        {
            LastError = ex.Message;
            SetState(TgWsProxyState.Error);
            await StopCoreAsync().ConfigureAwait(false);
        }
        finally
        {
            _gate.Release();
        }
    }

    public async Task StopAsync(CancellationToken ct = default)
    {
        await _gate.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            await StopCoreAsync().ConfigureAwait(false);
            SetState(TgWsProxyState.Stopped);
        }
        finally
        {
            _gate.Release();
        }
    }

    public string? BuildTelegramProxyUrl()
    {
        var config = TryLoadConfig();
        if (config is null)
            return null;

        var host = config.Value.Host;
        if (host == "127.0.0.1" || host == "0.0.0.0")
            host = "127.0.0.1";

        return $"tg://proxy?server={Uri.EscapeDataString(host)}&port={config.Value.Port}&secret=dd{config.Value.Secret}";
    }

    public Task OpenInTelegramAsync()
    {
        var url = BuildTelegramProxyUrl();
        if (string.IsNullOrEmpty(url))
            throw new InvalidOperationException("Ссылка прокси недоступна. Сначала включите Telegram.");

        var psi = new ProcessStartInfo(url) { UseShellExecute = true };
        SysProcess.Start(psi);
        return Task.CompletedTask;
    }

    public void Dispose()
    {
        StopCoreAsync().GetAwaiter().GetResult();
        _gate.Dispose();
    }

    private string ResolveEngineExePath()
    {
        var fileName = TgWsProxyReleaseClient.ResolveWindowsEngineAssetName();
        return Path.Combine(_paths.TgWsProxyDir, fileName);
    }

    private void SeedPortableData()
    {
        Directory.CreateDirectory(_paths.TgWsProxyDataDir);

        var configPath = Path.Combine(_paths.TgWsProxyDataDir, "config.json");
        if (!File.Exists(configPath))
        {
            var config = new Dictionary<string, object?>
            {
                ["port"] = 1443,
                ["host"] = "127.0.0.1",
                ["secret"] = Convert.ToHexString(RandomNumberGenerator.GetBytes(16)).ToLowerInvariant(),
                ["dc_ip"] = new[] { "2:149.154.167.220", "4:149.154.167.220" },
                ["verbose"] = false,
                ["check_updates"] = false,
                ["log_max_mb"] = 5,
                ["buf_kb"] = 256,
                ["pool_size"] = 4,
                ["cfproxy"] = true,
                ["cfproxy_user_domain"] = Array.Empty<string>(),
                ["cfproxy_worker_domain"] = Array.Empty<string>(),
                ["ws_keepalive_interval"] = 30,
                ["autostart"] = false,
                ["language"] = "ru"
            };

            var json = JsonSerializer.Serialize(config, new JsonSerializerOptions { WriteIndented = true });
            File.WriteAllText(configPath, json);
        }

        File.WriteAllText(Path.Combine(_paths.TgWsProxyDataDir, ".first_run_done_mtproto"), "");
        File.WriteAllText(Path.Combine(_paths.TgWsProxyDataDir, ".ipv6_warned"), "");
    }

    private (string Host, int Port, string Secret)? TryLoadConfig()
    {
        var configPath = Path.Combine(_paths.TgWsProxyDataDir, "config.json");
        if (!File.Exists(configPath))
            return null;

        try
        {
            using var doc = JsonDocument.Parse(File.ReadAllText(configPath));
            var root = doc.RootElement;
            var host = root.TryGetProperty("host", out var h) ? h.GetString() ?? "127.0.0.1" : "127.0.0.1";
            var port = root.TryGetProperty("port", out var p) ? p.GetInt32() : 1443;
            var secret = root.TryGetProperty("secret", out var s) ? s.GetString() ?? "" : "";
            return (host, port, secret);
        }
        catch
        {
            return null;
        }
    }

    private async Task<bool> WaitUntilListeningAsync(int port, CancellationToken ct)
    {
        for (var i = 0; i < 40; i++)
        {
            ct.ThrowIfCancellationRequested();

            if (IsProxyProcessRunning() && await IsPortOpenAsync(port, ct).ConfigureAwait(false))
                return true;

            if (_process is { HasExited: true } && !IsProxyProcessRunning())
                return false;

            await Task.Delay(250, ct).ConfigureAwait(false);
        }

        return IsProxyProcessRunning();
    }

    private static async Task<bool> IsPortOpenAsync(int port, CancellationToken ct)
    {
        try
        {
            using var client = new System.Net.Sockets.TcpClient();
            using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
            cts.CancelAfter(500);
            await client.ConnectAsync("127.0.0.1", port, cts.Token).ConfigureAwait(false);
            return true;
        }
        catch
        {
            return false;
        }
    }

    private Task StopCoreAsync()
    {
        try
        {
            if (_process is { HasExited: false })
            {
                _process.Kill(entireProcessTree: true);
                _process.WaitForExit(3000);
            }
        }
        catch
        {
            // Best-effort.
        }
        finally
        {
            _process?.Dispose();
            _process = null;
        }

        foreach (var name in ProcessNames)
        {
            foreach (var proc in SysProcess.GetProcessesByName(name))
            {
                try
                {
                    if (!proc.HasExited)
                        proc.Kill(entireProcessTree: true);
                }
                catch
                {
                    // Best-effort.
                }
                finally
                {
                    proc.Dispose();
                }
            }
        }

        return Task.CompletedTask;
    }

    private static long _lastProcessScanMs;
    private const int ProcessScanIntervalMs = 400;

    private bool IsProxyProcessRunning()
    {
        if (_process is { HasExited: false })
            return true;

        var now = Environment.TickCount64;
        if (now - _lastProcessScanMs < ProcessScanIntervalMs)
            return _process is { HasExited: false };

        _lastProcessScanMs = now;
        return ProcessNames.Any(name => SysProcess.GetProcessesByName(name).Length > 0);
    }

    private void SetState(TgWsProxyState state)
    {
        State = state;
        StateChanged?.Invoke(state);
    }
}
