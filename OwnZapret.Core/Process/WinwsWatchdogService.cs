using OwnZapret.Core.Configuration;
using OwnZapret.Core.Models;
using OwnZapret.Core.Profiles;

namespace OwnZapret.Core.Process;

public interface IWinwsWatchdogService
{
    event Action<string>? BypassLost;

    event Action? BypassRestored;

    void Start();

    void Stop();
}

public sealed class WinwsWatchdogService : IWinwsWatchdogService
{
    private readonly IZapretProcessService _processService;
    private readonly IProfileService _profileService;
    private readonly ConfigStore _configStore;
    private readonly SemaphoreSlim _restartGate = new(1, 1);

    private int _restartAttempts;
    private DateTime _windowStartUtc = DateTime.UtcNow;

    public WinwsWatchdogService(
        IZapretProcessService processService,
        IProfileService profileService,
        ConfigStore configStore)
    {
        _processService = processService;
        _profileService = profileService;
        _configStore = configStore;
    }

    public event Action<string>? BypassLost;

    public event Action? BypassRestored;

    public void Start() => _processService.StateChanged += OnStateChanged;

    public void Stop() => _processService.StateChanged -= OnStateChanged;

    private void OnStateChanged(ZapretState state)
    {
        if (state == ZapretState.Active)
        {
            _restartAttempts = 0;
            return;
        }

        if (state is not (ZapretState.Stopped or ZapretState.Error))
            return;

        if (!_processService.LastExitWasUnexpected)
            return;

        _ = TryRecoverAsync();
    }

    private async Task TryRecoverAsync()
    {
        var config = await _configStore.LoadAsync().ConfigureAwait(false);
        if (!config.WinwsWatchdogEnabled)
            return;

        var profileName = _processService.ActiveProfileFileName;
        if (string.IsNullOrWhiteSpace(profileName))
            return;

        if (!config.WinwsAutoRestart)
        {
            BypassLost?.Invoke("Обход отвалился — winws завершился.");
            return;
        }

        if (DateTime.UtcNow - _windowStartUtc > TimeSpan.FromMinutes(5))
        {
            _windowStartUtc = DateTime.UtcNow;
            _restartAttempts = 0;
        }

        if (_restartAttempts >= 3)
        {
            BypassLost?.Invoke("Обход отвалился — автоперезапуск не помог.");
            return;
        }

        if (!await _restartGate.WaitAsync(0).ConfigureAwait(false))
            return;

        try
        {
            _restartAttempts++;
            var profiles = await _profileService.DiscoverProfilesAsync().ConfigureAwait(false);
            var profile = profiles.FirstOrDefault(p =>
                string.Equals(p.FileName, profileName, StringComparison.OrdinalIgnoreCase));
            if (profile is null)
            {
                BypassLost?.Invoke("Обход отвалился — профиль не найден.");
                return;
            }

            await _processService.RestartAsync(profile, elevate: true).ConfigureAwait(false);
            if (_processService.State == ZapretState.Active)
                BypassRestored?.Invoke();
            else
                BypassLost?.Invoke("Обход отвалился — перезапуск не удался.");
        }
        catch
        {
            BypassLost?.Invoke("Обход отвалился — ошибка перезапуска.");
        }
        finally
        {
            _restartGate.Release();
        }
    }
}
