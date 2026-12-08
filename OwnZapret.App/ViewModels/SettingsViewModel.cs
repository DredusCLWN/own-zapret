using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using OwnZapret.Core.Configuration;
using OwnZapret.Core.Models;
using OwnZapret.Core.Diagnostics;
using OwnZapret.Core.Ping;
using OwnZapret.Core.Process;
using OwnZapret.Core.Profiles;
using OwnZapret.Core.Update;

namespace OwnZapret.App.ViewModels;

public partial class SettingsViewModel : ObservableObject
{
    private readonly ConfigStore _configStore;
    private readonly IUpdateService _updateService;
    private readonly IUserBypassListService _bypassListService;
    private readonly IProfileService _profileService;
    private readonly IZapretProcessService _processService;
    private readonly FlowsealSettingsService _flowsealSettings;
    private readonly IHostsUpdateService _hostsUpdate;
    private CancellationTokenSource? _saveDebounceCts;
    private CancellationTokenSource? _bypassSaveDebounceCts;
    private bool _bypassListReady;

    public SettingsViewModel(
        ConfigStore configStore,
        IUpdateService updateService,
        IUserBypassListService bypassListService,
        IProfileService profileService,
        IZapretProcessService processService,
        FlowsealSettingsService flowsealSettings,
        IHostsUpdateService hostsUpdate)
    {
        _configStore = configStore;
        _updateService = updateService;
        _bypassListService = bypassListService;
        _profileService = profileService;
        _processService = processService;
        _flowsealSettings = flowsealSettings;
        _hostsUpdate = hostsUpdate;
    }

    public ObservableCollection<PingTargetViewModel> PingTargets { get; } = [];

    [ObservableProperty]
    private bool _isCheckingUpdates;

    [ObservableProperty]
    private string _updateStatus = "";

    [ObservableProperty]
    private bool _isRunningAsAdmin;

    [ObservableProperty]
    private string _adminStatusText = "";

    [ObservableProperty]
    private string _bypassStatusText = "";

    [ObservableProperty]
    private string _mainListSummary = "";

    [ObservableProperty]
    private string _ipsetSummary = "";

    [ObservableProperty]
    private string _userListSummary = "";

    [ObservableProperty]
    private string _listsHealthStatus = "";

    [ObservableProperty]
    private string _listsHealthHint = "";

    [ObservableProperty]
    private bool _listsNeedAttention;

    [ObservableProperty]
    private bool _isRestartingZapret;

    [ObservableProperty]
    private string _bypassListText = "";

    [ObservableProperty]
    private bool _gameModeEnabled;

    [ObservableProperty]
    private bool _flowsealAutoUpdateCheck = true;

    [ObservableProperty]
    private bool _useExtendedTestTargets = true;

    [ObservableProperty]
    private bool _winwsWatchdogEnabled = true;

    [ObservableProperty]
    private bool _winwsAutoRestart = true;

    [ObservableProperty]
    private string _appGitHubRepo = "";

    [ObservableProperty]
    private string _hostsUpdateStatus = "";

    [ObservableProperty]
    private string _appUpdateStatus = "";

    [ObservableProperty]
    private bool _isCheckingAppUpdate;

    public async Task InitializeAsync()
    {
        var config = await _configStore.LoadAsync();
        _flowsealSettings.LoadIntoConfig(config);
        GameModeEnabled = config.GameModeEnabled;
        FlowsealAutoUpdateCheck = config.FlowsealAutoUpdateCheck;
        UseExtendedTestTargets = config.UseExtendedTestTargets;
        WinwsWatchdogEnabled = config.WinwsWatchdogEnabled;
        WinwsAutoRestart = config.WinwsAutoRestart;
        AppGitHubRepo = config.AppGitHubRepo ?? "";
        RefreshAdminStatus();

        await _bypassListService.EnsureMainListAsync();
        await _bypassListService.EnsureIpsetAllAsync();
        await _bypassListService.EnsureInitializedAsync(config.PingTargets.Select(t => t.Host));

        ApplyListsHealth(_bypassListService.GetListsHealth());

        _bypassListReady = false;
        BypassListText = _bypassListService.LoadUserListText();
        _bypassListReady = true;

        PingTargets.Clear();
        foreach (var target in config.PingTargets)
        {
            var vm = new PingTargetViewModel
            {
                Name = target.Name,
                Host = target.Host,
                Port = target.Port
            };
            WatchTarget(vm);
            PingTargets.Add(vm);
        }
    }

    partial void OnBypassListTextChanged(string value)
    {
        if (!_bypassListReady)
            return;

        ScheduleBypassSave();
    }

    partial void OnGameModeEnabledChanged(bool value) => _ = SavePreferencesAsync();

    partial void OnFlowsealAutoUpdateCheckChanged(bool value) => _ = SavePreferencesAsync();

    partial void OnUseExtendedTestTargetsChanged(bool value) => _ = SavePreferencesAsync();

    partial void OnWinwsWatchdogEnabledChanged(bool value) => _ = SavePreferencesAsync();

    partial void OnWinwsAutoRestartChanged(bool value) => _ = SavePreferencesAsync();

    partial void OnAppGitHubRepoChanged(string value) => _ = SavePreferencesAsync();

    private async Task SavePreferencesAsync()
    {
        var config = await _configStore.LoadAsync();
        config.GameModeEnabled = GameModeEnabled;
        config.FlowsealAutoUpdateCheck = FlowsealAutoUpdateCheck;
        config.UseExtendedTestTargets = UseExtendedTestTargets;
        config.WinwsWatchdogEnabled = WinwsWatchdogEnabled;
        config.WinwsAutoRestart = WinwsAutoRestart;
        config.AppGitHubRepo = string.IsNullOrWhiteSpace(AppGitHubRepo) ? null : AppGitHubRepo.Trim();
        _flowsealSettings.SyncFromConfig(config);
        await _configStore.SaveAsync(config);

        if (GameModeEnabled && _processService.IsActive)
        {
            await App.Current.Dispatcher.InvokeAsync(() =>
                BypassStatusText = "Игровой режим сохранён — перезапустите пресет для применения.");
        }
    }

    [RelayCommand]
    private async Task UpdateHostsAsync()
    {
        HostsUpdateStatus = "Проверка hosts…";
        try
        {
            var result = await _hostsUpdate.CheckAndApplyAsync();
            HostsUpdateStatus = result.Message;
        }
        catch (Exception ex)
        {
            HostsUpdateStatus = $"Ошибка: {ex.Message}";
        }
    }

    [RelayCommand(CanExecute = nameof(CanCheckAppUpdate))]
    private async Task CheckAppUpdateAsync()
    {
        IsCheckingAppUpdate = true;
        AppUpdateStatus = "Проверка релиза приложения…";
        try
        {
            var info = await _updateService.CheckAppUpdateAsync();
            if (info is null)
            {
                AppUpdateStatus = string.IsNullOrWhiteSpace(AppGitHubRepo)
                    ? "Укажите GitHub repo (owner/name) для проверки обновлений."
                    : "Не удалось проверить обновление.";
                return;
            }

            if (!info.IsUpdateAvailable)
            {
                AppUpdateStatus = $"Установлена актуальная версия {info.CurrentVersion}.";
                return;
            }

            var answer = System.Windows.MessageBox.Show(
                $"Доступна версия {info.LatestVersion} (сейчас {info.CurrentVersion}).\n\nСкачать zip?",
                "Обновление Own Zapret",
                System.Windows.MessageBoxButton.YesNo,
                System.Windows.MessageBoxImage.Information);

            if (answer != System.Windows.MessageBoxResult.Yes)
            {
                AppUpdateStatus = "Обновление отложено.";
                return;
            }

            var zipPath = await _updateService.DownloadAppUpdateAsync(info);
            if (zipPath is null)
            {
                AppUpdateStatus = "Не удалось скачать обновление.";
                return;
            }

            System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
            {
                FileName = "explorer.exe",
                Arguments = $"/select,\"{zipPath}\"",
                UseShellExecute = true
            });
            AppUpdateStatus = $"Скачано: {zipPath}. Распакуйте и замените файлы приложения.";
        }
        catch (Exception ex)
        {
            AppUpdateStatus = $"Ошибка: {ex.Message}";
        }
        finally
        {
            IsCheckingAppUpdate = false;
            CheckAppUpdateCommand.NotifyCanExecuteChanged();
        }
    }

    private bool CanCheckAppUpdate() => !IsCheckingAppUpdate;

    [RelayCommand]
    private async Task RefreshListsAsync()
    {
        BypassStatusText = "Проверка и восстановление списков…";
        try
        {
            var health = await _bypassListService.RefreshListsAsync();
            ApplyListsHealth(health);

            if (_bypassListService.NeedsReloadAfterSave && _processService.IsActive)
            {
                await Task.Run(RestartActiveProfileAsync).ConfigureAwait(true);
                _bypassListService.NeedsReloadAfterSave = false;
                BypassStatusText = "Списки восстановлены, пресет перезапущен.";
            }
            else
            {
                BypassStatusText = health.IsHealthy
                    ? "Списки в порядке."
                    : "Списки обновлены. Перезапустите zapret, если сайты не догружаются.";
            }
        }
        catch (Exception ex)
        {
            BypassStatusText = $"Ошибка: {ex.Message}";
        }
    }

    [RelayCommand(CanExecute = nameof(CanRestartZapret))]
    private async Task RestartZapretForListsAsync()
    {
        IsRestartingZapret = true;
        BypassStatusText = "Перезапуск пресета…";
        RestartZapretForListsCommand.NotifyCanExecuteChanged();

        try
        {
            var profile = await ResolveActiveProfileAsync().ConfigureAwait(true);
            await Task.Run(async () =>
                await _processService.RestartAsync(profile, elevate: true).ConfigureAwait(false))
                .ConfigureAwait(true);

            _bypassListService.NeedsReloadAfterSave = false;
            ApplyListsHealth(_bypassListService.GetListsHealth());
            BypassStatusText = _processService.State == ZapretState.Active
                ? "Пресет перезапущен — списки применены."
                : _processService.LastError ?? "Перезапуск не удался.";
        }
        catch (Exception ex)
        {
            BypassStatusText = $"Перезапуск не удался: {ex.Message}";
        }
        finally
        {
            IsRestartingZapret = false;
            RestartZapretForListsCommand.NotifyCanExecuteChanged();
        }
    }

    private bool CanRestartZapret() => !IsRestartingZapret && _processService.IsActive;

    private async Task<ZapretProfile> ResolveActiveProfileAsync()
    {
        var activeName = _processService.ActiveProfileFileName;
        if (string.IsNullOrWhiteSpace(activeName))
            throw new InvalidOperationException("Пресет не активен.");

        var profiles = await _profileService.DiscoverProfilesAsync().ConfigureAwait(false);
        return profiles.FirstOrDefault(p =>
                   string.Equals(p.FileName, activeName, StringComparison.OrdinalIgnoreCase))
               ?? throw new InvalidOperationException("Активный профиль не найден.");
    }

    private async Task RestartActiveProfileAsync()
    {
        var profile = await ResolveActiveProfileAsync().ConfigureAwait(false);
        await _processService.RestartAsync(profile, elevate: true).ConfigureAwait(false);
    }

    private void ApplyListsHealth(BypassListsHealth health)
    {
        MainListSummary = health.MainListSummary;
        IpsetSummary = health.IpsetSummary;
        UserListSummary = health.UserListSummary;
        ListsHealthStatus = health.IsHealthy && !health.NeedsZapretReload
            ? "Списки обхода: OK"
            : "Списки обхода: нужна проверка";
        ListsHealthHint = health.NeedsZapretReload
            ? "Списки изменились — перезапустите пресет для применения."
            : health.HealthHint;
        ListsNeedAttention = !health.IsHealthy || health.NeedsZapretReload;
        RestartZapretForListsCommand.NotifyCanExecuteChanged();
    }

    [RelayCommand]
    private void AppendPingTargetsToBypassList()
    {
        var lines = new HashSet<string>(
            UserBypassListService.ParseDomains(BypassListText.Split(['\r', '\n'], StringSplitOptions.None)),
            StringComparer.OrdinalIgnoreCase);

        foreach (var target in PingTargets)
        {
            var host = _bypassListService.NormalizeDomain(target.Host);
            if (!string.IsNullOrWhiteSpace(host))
                lines.Add(host);
        }

        _bypassListReady = false;
        BypassListText = string.Join(Environment.NewLine, lines.OrderBy(h => h, StringComparer.OrdinalIgnoreCase));
        _bypassListReady = true;
        ScheduleBypassSave();
        BypassStatusText = "Хосты из целей пинга добавлены в список.";
    }

    [RelayCommand]
    private void AddTarget()
    {
        var vm = new PingTargetViewModel
        {
            Name = "Новый",
            Host = "example.com",
            Port = 443
        };
        WatchTarget(vm);
        PingTargets.Add(vm);
        ScheduleSave();
    }

    private void WatchTarget(PingTargetViewModel target) =>
        target.PropertyChanged += (_, _) => ScheduleSave();

    private void ScheduleBypassSave()
    {
        _bypassSaveDebounceCts?.Cancel();
        _bypassSaveDebounceCts = new CancellationTokenSource();
        var token = _bypassSaveDebounceCts.Token;

        _ = Task.Run(async () =>
        {
            try
            {
                await Task.Delay(500, token).ConfigureAwait(false);
                await SaveBypassAsync().ConfigureAwait(false);
            }
            catch (OperationCanceledException)
            {
                // Debounced.
            }
        }, token);
    }

    private void ScheduleSave()
    {
        _saveDebounceCts?.Cancel();
        _saveDebounceCts = new CancellationTokenSource();
        var token = _saveDebounceCts.Token;

        _ = Task.Run(async () =>
        {
            try
            {
                await Task.Delay(350, token).ConfigureAwait(false);
                await SaveAsync().ConfigureAwait(false);
            }
            catch (OperationCanceledException)
            {
                // Debounced.
            }
        }, token);
    }

    [RelayCommand]
    private void RemoveTarget(PingTargetViewModel? target)
    {
        if (target is null)
            return;

        PingTargets.Remove(target);
        ScheduleSave();
    }

    private async Task SaveBypassAsync()
    {
        var text = BypassListText;
        await _bypassListService.SaveUserListTextAsync(text).ConfigureAwait(false);

        if (!_processService.IsActive)
        {
            await App.Current.Dispatcher.InvokeAsync(() =>
                BypassStatusText = "Доп. домены сохранены. Включите zapret для применения.");
            return;
        }

        var activeName = _processService.ActiveProfileFileName;
        var profiles = await _profileService.DiscoverProfilesAsync().ConfigureAwait(false);
        var profile = profiles.FirstOrDefault(p =>
            string.Equals(p.FileName, activeName, StringComparison.OrdinalIgnoreCase));

        if (profile is null)
        {
            await App.Current.Dispatcher.InvokeAsync(() =>
                BypassStatusText = "Доп. домены сохранены.");
            return;
        }

        try
        {
            await Task.Run(async () =>
                await _processService.RestartAsync(profile, elevate: true).ConfigureAwait(false))
                .ConfigureAwait(false);
            await App.Current.Dispatcher.InvokeAsync(() =>
            {
                BypassStatusText = "Доп. домены сохранены и применены (пресет перезапущен).";
                ApplyListsHealth(_bypassListService.GetListsHealth());
            });
        }
        catch (Exception ex)
        {
            await App.Current.Dispatcher.InvokeAsync(() =>
                BypassStatusText = $"Список сохранён, но перезапуск не удался: {ex.Message}");
        }
    }

    private async Task SaveAsync()
    {
        var config = await _configStore.LoadAsync();
        config.PingTargets = PingTargets
            .Select(t => new PingTarget
            {
                Name = t.Name,
                Host = t.Host,
                Port = t.Port
            })
            .ToList();

        await _configStore.SaveAsync(config);
    }

    [RelayCommand(CanExecute = nameof(CanCheckUpdates))]
    private async Task CheckUpdatesAsync()
    {
        IsCheckingUpdates = true;
        UpdateStatus = "Проверка обновлений…";

        try
        {
            var updated = await _updateService.UpdateFlowsealAsync();
            if (updated)
            {
                await _bypassListService.EnsureMainListAsync();
                await _bypassListService.EnsureIpsetAllAsync();
                await App.Current.Dispatcher.InvokeAsync(() =>
                    ApplyListsHealth(_bypassListService.GetListsHealth()));
            }

            UpdateStatus = updated
                ? "Обновление flowseal установлено (основной список доменов сохранён)"
                : "Обновлений нет";
        }
        catch (Exception ex)
        {
            UpdateStatus = $"Ошибка: {ex.Message}";
        }
        finally
        {
            IsCheckingUpdates = false;
            CheckUpdatesCommand.NotifyCanExecuteChanged();
        }
    }

    private bool CanCheckUpdates() => !IsCheckingUpdates;

    [RelayCommand]
    private void RestartAsAdmin()
    {
        if (ProcessElevation.IsRunningAsAdmin())
        {
            AdminStatusText = "Уже запущено от администратора.";
            return;
        }

        if (ProcessElevation.TryRestartElevated())
        {
            System.Windows.MessageBox.Show(
                "Подтвердите UAC. Программа перезапустится от администратора.",
                "Own Zapret",
                System.Windows.MessageBoxButton.OK,
                System.Windows.MessageBoxImage.Information);
            System.Windows.Application.Current.Shutdown();
        }
        else
            AdminStatusText = "UAC отклонён. Запустите Start-OwnZapret.bat снова.";
    }

    private void RefreshAdminStatus()
    {
        IsRunningAsAdmin = ProcessElevation.IsRunningAsAdmin();
        AdminStatusText = IsRunningAsAdmin
            ? "Права администратора: активны"
            : "Права администратора: нет (нужны для zapret и подбора стратегий)";
    }
}
