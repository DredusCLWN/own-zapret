using System.Reflection;
using CommunityToolkit.Mvvm.ComponentModel;
using OwnZapret.Core.Configuration;

namespace OwnZapret.App.ViewModels;

public partial class AboutViewModel : ObservableObject
{
    private readonly ConfigStore _configStore;

    public AboutViewModel(ConfigStore configStore)
    {
        _configStore = configStore;
        AppVersion = Assembly.GetExecutingAssembly().GetName().Version?.ToString(3) ?? "0.2.0";
    }

    [ObservableProperty]
    private string _appVersion = "0.2.0";

    [ObservableProperty]
    private string _flowsealVersion = "—";

    public async Task InitializeAsync()
    {
        var config = await _configStore.LoadAsync();
        FlowsealVersion = string.IsNullOrWhiteSpace(config.LastFlowsealVersion)
            ? "Не установлен"
            : config.LastFlowsealVersion;
    }
}
