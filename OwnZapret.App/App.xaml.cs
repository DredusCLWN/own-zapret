using System.IO;
using System.Windows;
using System.Windows.Media;
using Microsoft.Extensions.DependencyInjection;
using OwnZapret.App.Services;
using OwnZapret.App.ViewModels;
using OwnZapret.App.Views;
using OwnZapret.Core.Configuration;
using OwnZapret.Core.Paths;
using OwnZapret.Core.Diagnostics;
using OwnZapret.Core.Ping;
using OwnZapret.Core.Process;
using OwnZapret.Core.Profiles;
using OwnZapret.Core.Strategy;
using OwnZapret.Core.Telegram;
using OwnZapret.Core.Update;
using Wpf.Ui.Appearance;
using Wpf.Ui.Controls;

namespace OwnZapret.App;

public partial class App : Application
{
    private const string SingleInstanceMutexName = "Global\\OwnZapret_SingleInstance_v1";
    private const string ShowWindowEventName = "Global\\OwnZapret_ShowWindow_v1";
    private static Mutex? _singleInstanceMutex;
    private EventWaitHandle? _showWindowEvent;
    private CancellationTokenSource? _showWindowListenerCts;

    private IServiceProvider? _services;

    public static IServiceProvider Services =>
        ((App)Current)._services
        ?? throw new InvalidOperationException("DI container is not initialized.");

    private bool _fatalErrorShown;

    protected override async void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        if (IsEarlySplashMode(e.Args))
        {
            await RunEarlySplashAsync();
            return;
        }

        EarlySplash.Dismiss();

        if (!TryAcquireSingleInstance())
        {
            if (!TrySignalExistingInstance())
            {
                System.Windows.MessageBox.Show(
                    "Own Zapret уже запущен.\n\nПроверьте иконку в трее или закройте через «Выход».",
                    "Own Zapret",
                    System.Windows.MessageBoxButton.OK,
                    System.Windows.MessageBoxImage.Information);
            }

            Shutdown();
            return;
        }

        StartShowWindowListener();

        DispatcherUnhandledException += (_, args) =>
        {
            args.Handled = true;

            if (_fatalErrorShown)
                return;

            _fatalErrorShown = true;
            System.Windows.MessageBox.Show(
                args.Exception.Message,
                "Own Zapret — ошибка",
                System.Windows.MessageBoxButton.OK,
                System.Windows.MessageBoxImage.Warning);
        };

        ApplicationThemeManager.Apply(ApplicationTheme.Dark, WindowBackdropType.Mica);
        ApplicationAccentColorManager.Apply(
            Color.FromRgb(0x2D, 0xD4, 0xBF),
            ApplicationTheme.Dark);

        var services = new ServiceCollection();
        ConfigureServices(services);
        _services = services.BuildServiceProvider();

        var paths = _services.GetRequiredService<AppPaths>();
        paths.EnsureCreated();

        var splash = new SplashWindow();
        splash.Show();

        var mainWindow = _services.GetRequiredService<MainWindow>();
        MainWindow = mainWindow;

        var mainVm = _services.GetRequiredService<MainViewModel>();
        var progress = new Progress<string>(text => splash.SetStatus(text));

        try
        {
            splash.SetStatus("Инициализация…");
            await mainVm.RunStartupAsync(progress);
        }
        catch (Exception ex)
        {
            splash.SetStatus($"Ошибка: {ex.Message}");
            await Task.Delay(1200);
        }
        finally
        {
            splash.Close();
        }

        mainWindow.Show();
    }

    private static bool IsEarlySplashMode(string[] args) =>
        args.Any(a => string.Equals(a, "--early-splash", StringComparison.OrdinalIgnoreCase));

    private async Task RunEarlySplashAsync()
    {
        ApplicationThemeManager.Apply(ApplicationTheme.Dark, WindowBackdropType.Mica);
        ApplicationAccentColorManager.Apply(
            Color.FromRgb(0x2D, 0xD4, 0xBF),
            ApplicationTheme.Dark);

        EventWaitHandle? dismissEvent = null;
        try
        {
            dismissEvent = new EventWaitHandle(false, EventResetMode.AutoReset, EarlySplash.DismissEventName);
        }
        catch
        {
            // Continue with file-based dismiss only.
        }

        var splash = new SplashWindow(earlyMode: true);
        splash.Show();

        while (splash.IsVisible)
        {
            if (dismissEvent?.WaitOne(200) == true)
                break;

            var statusCode = EarlySplash.ReadStatusCode();
            if (string.Equals(statusCode, EarlySplash.CodeDismiss, StringComparison.Ordinal))
                break;

            await Task.Delay(100);
        }

        splash.Close();
        Shutdown();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        try
        {
            _services?.GetService<IZapretProcessService>()?.StopAsync().GetAwaiter().GetResult();
            _services?.GetService<ITgWsProxyService>()?.StopAsync().GetAwaiter().GetResult();
        }
        catch
        {
            // Best-effort shutdown.
        }

        _showWindowListenerCts?.Cancel();
        _showWindowEvent?.Dispose();
        _singleInstanceMutex?.ReleaseMutex();
        _singleInstanceMutex?.Dispose();
        base.OnExit(e);
    }

    private static bool TryAcquireSingleInstance()
    {
        try
        {
            _singleInstanceMutex = new Mutex(true, SingleInstanceMutexName, out var createdNew);
            return createdNew;
        }
        catch
        {
            return true;
        }
    }

    private static bool TrySignalExistingInstance()
    {
        try
        {
            using var showEvent = EventWaitHandle.OpenExisting(ShowWindowEventName);
            showEvent.Set();
            return true;
        }
        catch
        {
            return false;
        }
    }

    private void StartShowWindowListener()
    {
        try
        {
            _showWindowEvent = new EventWaitHandle(false, EventResetMode.AutoReset, ShowWindowEventName);
        }
        catch
        {
            return;
        }

        _showWindowListenerCts = new CancellationTokenSource();
        var token = _showWindowListenerCts.Token;

        _ = Task.Run(() =>
        {
            while (!token.IsCancellationRequested && _showWindowEvent is not null)
            {
                try
                {
                    if (!_showWindowEvent.WaitOne(TimeSpan.FromMilliseconds(500)))
                        continue;
                }
                catch (ObjectDisposedException)
                {
                    break;
                }

                if (token.IsCancellationRequested)
                    break;

                Dispatcher.Invoke(() =>
                {
                    if (MainWindow is Views.MainWindow mainWindow)
                        mainWindow.ShowFromTray();
                });
            }
        }, token);
    }

    private static void ConfigureServices(IServiceCollection services)
    {
        services.AddSingleton(_ => new AppPaths());
        services.AddSingleton(sp => new ConfigStore(sp.GetRequiredService<AppPaths>()));
        services.AddSingleton<IProfileService, ProfileService>();
        services.AddSingleton<IUserBypassListService, UserBypassListService>();
        services.AddSingleton<IZapretProcessService, ZapretProcessService>();
        services.AddSingleton<IReachabilityService, ReachabilityService>();
        services.AddSingleton<IDnsDiagnosticsService, DnsDiagnosticsService>();
        services.AddSingleton<INetworkDiagnosticsService, NetworkDiagnosticsService>();
        services.AddSingleton<FlowsealSettingsService>();
        services.AddSingleton<AppReleaseClient>();
        services.AddSingleton<IHostsUpdateService, HostsUpdateService>();
        services.AddSingleton<IFixAccessService, FixAccessService>();
        services.AddSingleton<IWinwsWatchdogService, WinwsWatchdogService>();
        services.AddSingleton<FlowsealReleaseClient>();
        services.AddSingleton<IUpdateService, UpdateService>();
        services.AddSingleton<IBestPresetService, BestPresetService>();
        services.AddSingleton<ZapretBenchmarkGuard>();
        services.AddSingleton<ITgWsProxyService, TgWsProxyService>();
        services.AddSingleton<Func<IProfileActivationService>>(sp => () => sp.GetRequiredService<HomeViewModel>());
        services.AddSingleton<StrategyTestCoordinator>();
        services.AddSingleton<FixAccessCoordinator>();

        services.AddSingleton<HomeViewModel>();
        services.AddSingleton<ToolsViewModel>();
        services.AddSingleton<SettingsViewModel>();
        services.AddSingleton<AboutViewModel>();
        services.AddSingleton<MainViewModel>();
        services.AddSingleton<TrayIconService>();
        services.AddSingleton<MainWindow>();
    }
}
