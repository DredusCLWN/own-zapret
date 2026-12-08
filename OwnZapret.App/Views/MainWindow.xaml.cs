using System.ComponentModel;
using System.Windows;
using OwnZapret.App.Helpers;
using OwnZapret.App.Services;
using OwnZapret.App.ViewModels;
using Wpf.Ui.Controls;

namespace OwnZapret.App.Views;

public partial class MainWindow : FluentWindow
{
    private readonly TrayIconService _trayIconService;

    public MainWindow(MainViewModel viewModel, TrayIconService trayIconService)
    {
        InitializeComponent();
        DataContext = viewModel;
        _trayIconService = trayIconService;

        Loaded += OnLoadedAsync;
        viewModel.PropertyChanged += OnViewModelPropertyChanged;
    }

    private async void OnLoadedAsync(object sender, RoutedEventArgs e)
    {
        Loaded -= OnLoadedAsync;
        WindowAnimationHelper.PlayWindowEnter(RootGrid);
        WindowAnimationHelper.PlayPageEnter(PageHost);

        _trayIconService.Initialize(this);
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(MainViewModel.CurrentPage))
            WindowAnimationHelper.PlayPageEnter(PageHost);
    }

    public void ShowFromTray()
    {
        Show();
        WindowState = WindowState.Normal;
        Activate();
        WindowAnimationHelper.PlayWindowEnter(RootGrid);
    }
}
