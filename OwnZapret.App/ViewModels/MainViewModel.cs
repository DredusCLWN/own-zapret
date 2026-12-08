using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using OwnZapret.App.Views.Pages;
using OwnZapret.Core.Update;

namespace OwnZapret.App.ViewModels;

public partial class MainViewModel : ObservableObject
{
    public MainViewModel(
        HomeViewModel homeViewModel,
        ToolsViewModel toolsViewModel,
        SettingsViewModel settingsViewModel,
        AboutViewModel aboutViewModel,
        IUpdateService updateService)
    {
        Home = homeViewModel;
        Tools = toolsViewModel;
        Settings = settingsViewModel;
        About = aboutViewModel;
        _updateService = updateService;

        HomePage = new HomePage { DataContext = Home };
        ToolsPage = new ToolsPage { DataContext = Tools };
        SettingsPage = new SettingsPage { DataContext = Settings };
        AboutPage = new AboutPage { DataContext = About };

        CurrentPage = HomePage;
        CurrentNav = "Home";
    }

    public HomeViewModel Home { get; }

    public ToolsViewModel Tools { get; }

    public SettingsViewModel Settings { get; }

    public AboutViewModel About { get; }

    public HomePage HomePage { get; }

    public ToolsPage ToolsPage { get; }

    public SettingsPage SettingsPage { get; }

    public AboutPage AboutPage { get; }

    [ObservableProperty]
    private object _currentPage;

    [ObservableProperty]
    private string _currentNav = "Home";

    private readonly IUpdateService _updateService;

    public async Task RunStartupAsync(IProgress<string>? status = null)
    {
        Home.IsBootstrapping = true;

        try
        {
            if (_updateService.IsFlowsealBootstrapRequired)
            {
                var message = "Загрузка zapret с GitHub…";
                Home.BootstrapStatus = message;
                status?.Report(message);

                using var cts = new CancellationTokenSource(TimeSpan.FromSeconds(90));
                await Task.Run(
                    () => _updateService.UpdateFlowsealAsync(cts.Token),
                    cts.Token).ConfigureAwait(true);
            }
            else
            {
                _ = Task.Run(async () =>
                {
                    try
                    {
                        using var cts = new CancellationTokenSource(TimeSpan.FromSeconds(90));
                        await _updateService.CheckAndApplyAllUpdatesAsync(cts.Token).ConfigureAwait(false);
                    }
                    catch
                    {
                        // Фоновое обновление не критично.
                    }
                });
            }

            status?.Report("Загрузка профилей…");
            await Home.InitializeAsync();
            await Settings.InitializeAsync();
            await About.InitializeAsync();
            Home.BootstrapStatus = "";
        }
        catch (Exception ex)
        {
            var detail = ex.InnerException?.Message ?? ex.Message;
            Home.BootstrapStatus =
                "Не удалось загрузить zapret.\n\n" +
                "• Положите папку flowseal рядом с exe и перезапустите\n" +
                "• или запустите Import-Flowseal.bat\n" +
                "• или включите VPN для GitHub\n\n" +
                detail;
        }
        finally
        {
            Home.IsBootstrapping = false;
        }
    }

    [RelayCommand]
    private void Navigate(string page)
    {
        CurrentNav = page;
        CurrentPage = page switch
        {
            "Tools" => ToolsPage,
            "Settings" => SettingsPage,
            "About" => AboutPage,
            _ => HomePage
        };
    }
}
