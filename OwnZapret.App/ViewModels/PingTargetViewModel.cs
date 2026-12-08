using CommunityToolkit.Mvvm.ComponentModel;

namespace OwnZapret.App.ViewModels;

public partial class PingTargetViewModel : ObservableObject
{
    [ObservableProperty]
    private string _name = "";

    [ObservableProperty]
    private string _host = "";

    [ObservableProperty]
    private int _port = 443;
}
