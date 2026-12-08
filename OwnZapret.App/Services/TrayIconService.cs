using System.Windows;
using Hardcodet.Wpf.TaskbarNotification;
using OwnZapret.App.Helpers;
using OwnZapret.App.ViewModels;
using OwnZapret.App.Views;
using OwnZapret.Core.Models;
using OwnZapret.Core.Process;

namespace OwnZapret.App.Services;

public sealed class TrayIconService : IDisposable
{
    private readonly IZapretProcessService _processService;
    private readonly HomeViewModel _homeViewModel;
    private readonly ZapretBenchmarkGuard _benchmarkGuard;
    private MainWindow? _mainWindow;
    private TaskbarIcon? _taskbarIcon;
    private bool _isExplicitExit;

    public TrayIconService(
        IZapretProcessService processService,
        HomeViewModel homeViewModel,
        ZapretBenchmarkGuard benchmarkGuard)
    {
        _processService = processService;
        _homeViewModel = homeViewModel;
        _benchmarkGuard = benchmarkGuard;
    }

    public void Initialize(MainWindow mainWindow)
    {
        _mainWindow = mainWindow;
        _taskbarIcon = new TaskbarIcon
        {
            ToolTipText = "Own Zapret",
            Icon = TrayIconFactory.GetIcon(_processService.State),
            Visibility = Visibility.Visible
        };

        _taskbarIcon.TrayMouseDoubleClick += (_, _) => ShowMainWindow();

        var menu = new System.Windows.Controls.ContextMenu();
        var openItem = new System.Windows.Controls.MenuItem { Header = "Открыть" };
        openItem.Click += (_, _) => ShowMainWindow();

        var toggleItem = new System.Windows.Controls.MenuItem { Header = "Включить / Отключить" };
        toggleItem.Click += async (_, _) => await _homeViewModel.ToggleCommand.ExecuteAsync(null);

        var exitItem = new System.Windows.Controls.MenuItem { Header = "Выход" };
        exitItem.Click += (_, _) => ExitApplication();

        menu.Items.Add(openItem);
        menu.Items.Add(toggleItem);
        menu.Items.Add(new System.Windows.Controls.Separator());
        menu.Items.Add(exitItem);
        _taskbarIcon.ContextMenu = menu;

        _processService.StateChanged += OnStateChanged;
        _benchmarkGuard.StateChanged += OnBenchmarkGuardStateChanged;
        _mainWindow.Closing += OnMainWindowClosing;
    }

    public void RequestExit() => ExitApplication();

    private void OnStateChanged(ZapretState state)
    {
        if (_benchmarkGuard.IsBusy || _taskbarIcon is null)
            return;

        App.Current.Dispatcher.BeginInvoke(
            System.Windows.Threading.DispatcherPriority.Background,
            () => UpdateTrayIcon(state));
    }

    private void OnBenchmarkGuardStateChanged()
    {
        if (_benchmarkGuard.IsBusy || _taskbarIcon is null)
            return;

        App.Current.Dispatcher.BeginInvoke(
            System.Windows.Threading.DispatcherPriority.Background,
            () => UpdateTrayIcon(_processService.State));
    }

    private void UpdateTrayIcon(ZapretState state)
    {
        if (_taskbarIcon is null)
            return;

        _taskbarIcon.Icon = TrayIconFactory.GetIcon(state);
        _taskbarIcon.ToolTipText = $"Own Zapret — {ZapretStateHelper.ToDisplayText(state)}";
    }

    private void OnMainWindowClosing(object? sender, System.ComponentModel.CancelEventArgs e)
    {
        if (_isExplicitExit || _mainWindow is null)
            return;

        e.Cancel = true;
        _mainWindow.Hide();
    }

    private void ShowMainWindow()
    {
        if (_mainWindow is null)
            return;

        _mainWindow.Show();
        _mainWindow.WindowState = WindowState.Normal;
        _mainWindow.Activate();
    }

    private void ExitApplication()
    {
        _isExplicitExit = true;
        if (_mainWindow is not null)
            _mainWindow.Closing -= OnMainWindowClosing;

        _ = StopZapretAndShutdownAsync();
    }

    private async Task StopZapretAndShutdownAsync()
    {
        try
        {
            await _homeViewModel.StopInternalAsync().ConfigureAwait(true);
        }
        catch
        {
            // Best-effort.
        }

        _taskbarIcon?.Dispose();
        App.Current.Shutdown();
    }

    public void Dispose()
    {
        _processService.StateChanged -= OnStateChanged;
        _benchmarkGuard.StateChanged -= OnBenchmarkGuardStateChanged;
        if (_mainWindow is not null)
            _mainWindow.Closing -= OnMainWindowClosing;
        _taskbarIcon?.Dispose();
    }
}
