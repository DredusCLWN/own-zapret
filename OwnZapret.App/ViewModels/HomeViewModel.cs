using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using OwnZapret.App.Helpers;
using OwnZapret.App.Services;
using OwnZapret.Core.Configuration;
using OwnZapret.Core.Models;
using OwnZapret.Core.Ping;
using OwnZapret.Core.Process;
using OwnZapret.Core.Profiles;
using OwnZapret.Core.Telegram;

namespace OwnZapret.App.ViewModels;

public partial class HomeViewModel : ObservableObject, IProfileActivationService
{
    private readonly IProfileService _profileService;
    private readonly IZapretProcessService _processService;
    private readonly INetworkDiagnosticsService _diagnosticsService;
    private readonly ITgWsProxyService _tgWsProxyService;
    private readonly ConfigStore _configStore;
    private readonly ZapretBenchmarkGuard _benchmarkGuard;
    private readonly IUserBypassListService _bypassListService;

    private AppConfig _config = new();
    private CancellationTokenSource? _operationCts;
    private bool _suppressProfileSwitch;
    private int _profileSwitchVersion;

    public HomeViewModel(
        IProfileService profileService,
        IZapretProcessService processService,
        INetworkDiagnosticsService diagnosticsService,
        ITgWsProxyService tgWsProxyService,
        ConfigStore configStore,
        StrategyTestCoordinator strategyTest,
        FixAccessCoordinator fixAccess,
        ZapretBenchmarkGuard benchmarkGuard,
        IUserBypassListService bypassListService,
        IWinwsWatchdogService watchdog)
    {
        _profileService = profileService;
        _processService = processService;
        _diagnosticsService = diagnosticsService;
        _tgWsProxyService = tgWsProxyService;
        _configStore = configStore;
        _benchmarkGuard = benchmarkGuard;
        _bypassListService = bypassListService;
        StrategyTest = strategyTest;
        FixAccess = fixAccess;

        strategyTest.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName is nameof(StrategyTestCoordinator.IsRunning)
                or nameof(StrategyTestCoordinator.Status)
                or nameof(StrategyTestCoordinator.RecommendedProfile))
            {
                OnPropertyChanged(nameof(StrategyTest));
                RunStrategyTestCommand.NotifyCanExecuteChanged();
                CancelStrategyTestCommand.NotifyCanExecuteChanged();
                RunFixAccessCommand.NotifyCanExecuteChanged();
            }
        };
        fixAccess.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName is nameof(FixAccessCoordinator.IsRunning)
                or nameof(FixAccessCoordinator.Status)
                or nameof(FixAccessCoordinator.Summary))
            {
                OnPropertyChanged(nameof(FixAccess));
                RunFixAccessCommand.NotifyCanExecuteChanged();
                CancelFixAccessCommand.NotifyCanExecuteChanged();
                RunStrategyTestCommand.NotifyCanExecuteChanged();
            }
        };
        benchmarkGuard.StateChanged += OnBenchmarkGuardStateChanged;

        watchdog.BypassLost += OnBypassLost;
        watchdog.BypassRestored += OnBypassRestored;
        watchdog.Start();

        _processService.StateChanged += OnProcessStateChanged;
        _tgWsProxyService.StateChanged += OnTgWsProxyStateChanged;
        UpdateStateUi(_processService.State);
        UpdateTelegramUi(_tgWsProxyService.State);
    }

    public StrategyTestCoordinator StrategyTest { get; }

    public FixAccessCoordinator FixAccess { get; }

    public bool IsStrategyBusy => StrategyTest.IsRunning || FixAccess.IsRunning;

    [RelayCommand(CanExecute = nameof(CanRunFixAccess))]
    private async Task RunFixAccessAsync()
    {
        if (FixAccess.RunCommand.CanExecute(null))
            await FixAccess.RunCommand.ExecuteAsync(null);
    }

    [RelayCommand(CanExecute = nameof(CanCancelFixAccess))]
    private void CancelFixAccess() => FixAccess.CancelCommand.Execute(null);

    private bool CanRunFixAccess() => FixAccess.RunCommand.CanExecute(null);

    private bool CanCancelFixAccess() => FixAccess.CancelCommand.CanExecute(null);

    [RelayCommand(CanExecute = nameof(CanRunStrategyTest))]
    private async Task RunStrategyTestAsync()
    {
        if (StrategyTest.RunCommand.CanExecute(null))
            await StrategyTest.RunCommand.ExecuteAsync(null);
    }

    [RelayCommand(CanExecute = nameof(CanCancelStrategyTest))]
    private void CancelStrategyTest() => StrategyTest.CancelCommand.Execute(null);

    private bool CanRunStrategyTest() => StrategyTest.RunCommand.CanExecute(null);

    private bool CanCancelStrategyTest() => StrategyTest.CancelCommand.CanExecute(null);

    public ObservableCollection<ZapretProfile> Profiles { get; } = [];

    public ObservableCollection<PingResultViewModel> PingResults { get; } = [];

    [ObservableProperty]
    private ZapretProfile? _selectedProfile;

    [ObservableProperty]
    private string _selectedProfileName = "—";

    [ObservableProperty]
    private ZapretState _state;

    [ObservableProperty]
    private string _statusText = ZapretStateHelper.ToDisplayText(ZapretState.Stopped);

    [ObservableProperty]
    private bool _isBusy;

    [ObservableProperty]
    private bool _isPinging;

    [ObservableProperty]
    private string _toggleButtonText = "Включить";

    [ObservableProperty]
    private bool _isBootstrapping;

    [ObservableProperty]
    private string _bootstrapStatus = "";

    [ObservableProperty]
    private TgWsProxyState _telegramState;

    [ObservableProperty]
    private string _telegramStatusText = "Telegram: выкл";

    [ObservableProperty]
    private bool _isTelegramBusy;

    public bool IsRunning => ZapretStateHelper.IsRunning(State);

    public bool IsTelegramActive => TelegramState == TgWsProxyState.Active;

    public string TelegramButtonLabel => IsTelegramActive ? "Отключить Telegram" : "Telegram";

    public async Task InitializeAsync()
    {
        _config = await _configStore.LoadAsync();
        if (ConfigNormalizer.Apply(_config))
            await _configStore.SaveAsync(_config);

        await _bypassListService.EnsureMainListAsync();
        await _bypassListService.EnsureInitializedAsync(
            _config.PingTargets.Select(t => t.Host));

        await RefreshProfilesAsync();
        await ApplyBypassDataReloadIfNeededAsync();
    }

    private async Task ApplyBypassDataReloadIfNeededAsync()
    {
        if (!_bypassListService.NeedsReloadAfterSave)
            return;

        _bypassListService.NeedsReloadAfterSave = false;

        if (SelectedProfile is null || !ZapretStateHelper.IsRunning(_processService.State))
            return;

        try
        {
            await _processService.RestartAsync(SelectedProfile, elevate: true).ConfigureAwait(false);
        }
        catch
        {
            // Best-effort: пользователь может переключить профиль вручную.
        }
    }

    public async Task RefreshProfilesAsync()
    {
        _suppressProfileSwitch = true;
        try
        {
            Profiles.Clear();
            foreach (var profile in await _profileService.DiscoverProfilesAsync())
                Profiles.Add(profile);

            if (Profiles.Count == 0)
            {
                SelectedProfile = null;
                SelectedProfileName = "Нет профилей";
                return;
            }

            SelectedProfile = Profiles.FirstOrDefault(p =>
                                 string.Equals(p.FileName, _config.SelectedProfile, StringComparison.OrdinalIgnoreCase))
                             ?? Profiles[0];
        }
        finally
        {
            _suppressProfileSwitch = false;
        }
    }

    public void RefreshProfiles() => _ = RefreshProfilesAsync();

    public async Task SelectProfileAsync(ZapretProfile profile)
    {
        _config = await _configStore.LoadAsync();
        _config.SelectedProfile = profile.FileName;
        await _configStore.SaveAsync(_config);

        var match = Profiles.FirstOrDefault(p =>
            string.Equals(p.FileName, profile.FileName, StringComparison.OrdinalIgnoreCase));
        if (match is not null)
        {
            _suppressProfileSwitch = true;
            try
            {
                SelectedProfile = match;
            }
            finally
            {
                _suppressProfileSwitch = false;
            }
        }
    }

    public async Task EnableProfileAsync(ZapretProfile profile, CancellationToken ct = default)
    {
        _suppressProfileSwitch = true;
        try
        {
            await SelectProfileAsync(profile);
            await _processService.StartAsync(profile, elevate: true, ct);
        }
        finally
        {
            _suppressProfileSwitch = false;
            if (!_benchmarkGuard.IsBusy)
            {
                App.Current.Dispatcher.BeginInvoke(
                    System.Windows.Threading.DispatcherPriority.Background,
                    () => UpdateStateUi(_processService.State));
            }
        }
    }

    partial void OnSelectedProfileChanged(ZapretProfile? value)
    {
        SelectedProfileName = value?.DisplayName ?? "—";
        _ = SaveSelectedProfileAsync(value);

        if (_suppressProfileSwitch || value is null)
            return;

        if (_processService.State is not (ZapretState.Active or ZapretState.Starting))
            return;

        if (string.Equals(_processService.ActiveProfileFileName, value.FileName, StringComparison.OrdinalIgnoreCase))
            return;

        _ = SwitchProfileAsync(value);
    }

    private async Task SwitchProfileAsync(ZapretProfile profile)
    {
        var version = Interlocked.Increment(ref _profileSwitchVersion);
        IsBusy = true;
        _operationCts?.Cancel();
        _operationCts?.Dispose();
        _operationCts = new CancellationTokenSource();

        try
        {
            await _processService.StartAsync(profile, elevate: true, _operationCts.Token);
        }
        catch (OperationCanceledException)
        {
            // Ignore.
        }
        finally
        {
            if (version == _profileSwitchVersion)
            {
                IsBusy = false;
                _operationCts?.Dispose();
                _operationCts = null;
            }
        }
    }

    partial void OnIsBusyChanged(bool value) => ToggleCommand.NotifyCanExecuteChanged();

    partial void OnIsBootstrappingChanged(bool value)
    {
        ToggleCommand.NotifyCanExecuteChanged();
        PingCommand.NotifyCanExecuteChanged();
        ToggleTelegramCommand.NotifyCanExecuteChanged();
        OpenTelegramCommand.NotifyCanExecuteChanged();
        RunStrategyTestCommand.NotifyCanExecuteChanged();
        CancelStrategyTestCommand.NotifyCanExecuteChanged();
    }

    private async Task SaveSelectedProfileAsync(ZapretProfile? profile)
    {
        if (profile is null)
            return;

        _config.SelectedProfile = profile.FileName;
        await _configStore.SaveAsync(_config);
    }

    [RelayCommand(CanExecute = nameof(CanToggleTelegram))]
    private async Task ToggleTelegramAsync()
    {
        if (IsTelegramActive)
        {
            await StopTelegramInternalAsync();
            return;
        }

        IsTelegramBusy = true;
        try
        {
            await _tgWsProxyService.StartAsync();
            if (_tgWsProxyService.State == TgWsProxyState.Active)
                await _tgWsProxyService.OpenInTelegramAsync();
        }
        catch (Exception ex)
        {
            System.Windows.MessageBox.Show(
                ex.Message,
                "Telegram прокси",
                System.Windows.MessageBoxButton.OK,
                System.Windows.MessageBoxImage.Warning);
        }
        finally
        {
            IsTelegramBusy = false;
            NotifyTelegramCommands();
        }
    }

    [RelayCommand(CanExecute = nameof(CanOpenTelegram))]
    private async Task OpenTelegramAsync()
    {
        try
        {
            if (!IsTelegramActive)
                await _tgWsProxyService.StartAsync();

            await _tgWsProxyService.OpenInTelegramAsync();
        }
        catch (Exception ex)
        {
            System.Windows.MessageBox.Show(
                ex.Message,
                "Telegram",
                System.Windows.MessageBoxButton.OK,
                System.Windows.MessageBoxImage.Warning);
        }
    }

    private bool CanToggleTelegram() => !IsTelegramBusy && !IsBootstrapping;

    private bool CanOpenTelegram() => !IsTelegramBusy && !IsBootstrapping;

    private async Task StopTelegramInternalAsync()
    {
        IsTelegramBusy = true;
        try
        {
            await _tgWsProxyService.StopAsync();
        }
        finally
        {
            IsTelegramBusy = false;
            NotifyTelegramCommands();
        }
    }

    [RelayCommand(CanExecute = nameof(CanToggle))]
    private async Task ToggleAsync()
    {
        if (IsRunning)
        {
            await StopInternalAsync();
            return;
        }

        if (SelectedProfile is null)
            return;

        IsBusy = true;
        _operationCts?.Dispose();
        _operationCts = new CancellationTokenSource();

        try
        {
            _config = await _configStore.LoadAsync();
            await _processService.StartAsync(SelectedProfile, elevate: true, _operationCts.Token);
        }
        catch (OperationCanceledException)
        {
            // Ignore.
        }
        finally
        {
            IsBusy = false;
            _operationCts?.Dispose();
            _operationCts = null;
        }
    }

    private bool CanToggle() => !IsBusy && !IsBootstrapping && (IsRunning || SelectedProfile is not null);

    public void ReplacePingResults(IEnumerable<PingResultViewModel> items)
    {
        PingResults.Clear();
        foreach (var item in items)
            PingResults.Add(item);
    }

    [RelayCommand(CanExecute = nameof(CanPing))]
    private async Task PingAsync()
    {
        IsPinging = true;
        PingResults.Clear();

        try
        {
            _config = await _configStore.LoadAsync();
            var targets = DiagnosticTargetsCatalog.Resolve(_config.PingTargets, _config.UseExtendedTestTargets);
            var results = await _diagnosticsService.RunAsync(targets);
            foreach (var result in results)
                PingResults.Add(new PingResultViewModel(result));
        }
        finally
        {
            IsPinging = false;
            PingCommand.NotifyCanExecuteChanged();
        }
    }

    private bool CanPing() =>
        !IsPinging && !IsBootstrapping && !_benchmarkGuard.IsBusy;

    private void OnBypassLost(string message)
    {
        System.Windows.Application.Current.Dispatcher.BeginInvoke(() =>
        {
            BootstrapStatus = message;
            UpdateStateUi(_processService.State);
        });
    }

    private void OnBypassRestored()
    {
        System.Windows.Application.Current.Dispatcher.BeginInvoke(() =>
        {
            BootstrapStatus = "Обход восстановлен автоматически.";
            UpdateStateUi(_processService.State);
        });
    }

    public async Task StopInternalAsync()
    {
        IsBusy = true;
        try
        {
            _operationCts?.Cancel();
            await _processService.StopAsync();
        }
        finally
        {
            IsBusy = false;
        }
    }

    public async Task StopTelegramAsync() => await StopTelegramInternalAsync();

    private void OnBenchmarkGuardStateChanged()
    {
        RunStrategyTestCommand.NotifyCanExecuteChanged();
        CancelStrategyTestCommand.NotifyCanExecuteChanged();
        RunFixAccessCommand.NotifyCanExecuteChanged();
        CancelFixAccessCommand.NotifyCanExecuteChanged();
        ToggleCommand.NotifyCanExecuteChanged();
        PingCommand.NotifyCanExecuteChanged();

        if (_benchmarkGuard.IsBusy)
            return;

        App.Current.Dispatcher.BeginInvoke(
            System.Windows.Threading.DispatcherPriority.Background,
            () => UpdateStateUi(_processService.State));
    }

    private void OnProcessStateChanged(ZapretState state)
    {
        if (_benchmarkGuard.IsBusy)
            return;

        App.Current.Dispatcher.BeginInvoke(
            System.Windows.Threading.DispatcherPriority.Background,
            () => UpdateStateUi(state));
    }

    private void OnTgWsProxyStateChanged(TgWsProxyState state) =>
        App.Current.Dispatcher.BeginInvoke(() => UpdateTelegramUi(state));

    private void UpdateStateUi(ZapretState state)
    {
        State = state;
        StatusText = state switch
        {
            ZapretState.Error when !string.IsNullOrWhiteSpace(_processService.LastError)
                => _processService.LastError!,
            _ => ZapretStateHelper.ToDisplayText(state)
        };
        ToggleButtonText = ZapretStateHelper.IsRunning(state) ? "Отключить" : "Включить";

        if (state is ZapretState.Active or ZapretState.Error or ZapretState.Stopped)
            IsBusy = false;

        OnPropertyChanged(nameof(IsRunning));
        ToggleCommand.NotifyCanExecuteChanged();
        PingCommand.NotifyCanExecuteChanged();
    }

    private void UpdateTelegramUi(TgWsProxyState state)
    {
        TelegramState = state;
        TelegramStatusText = state switch
        {
            TgWsProxyState.Active => "Telegram: подключено",
            TgWsProxyState.Starting => "Telegram: запуск…",
            TgWsProxyState.Stopping => "Telegram: остановка…",
            TgWsProxyState.Error when !string.IsNullOrWhiteSpace(_tgWsProxyService.LastError)
                => _tgWsProxyService.LastError!,
            _ => "Telegram: выкл"
        };

        OnPropertyChanged(nameof(IsTelegramActive));
        OnPropertyChanged(nameof(TelegramButtonLabel));
        NotifyTelegramCommands();
    }

    private void NotifyTelegramCommands()
    {
        ToggleTelegramCommand.NotifyCanExecuteChanged();
        OpenTelegramCommand.NotifyCanExecuteChanged();
    }
}
