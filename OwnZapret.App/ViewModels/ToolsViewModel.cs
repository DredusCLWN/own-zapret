using System.Collections.ObjectModel;

using CommunityToolkit.Mvvm.ComponentModel;

using CommunityToolkit.Mvvm.Input;

using OwnZapret.Core.Configuration;

using OwnZapret.Core.Ping;



namespace OwnZapret.App.ViewModels;



public partial class ToolsViewModel : ObservableObject

{

    private readonly HomeViewModel _homeViewModel;

    private readonly INetworkDiagnosticsService _diagnosticsService;

    private readonly ConfigStore _configStore;

    private readonly StrategyTestCoordinator _strategyTest;



    public ToolsViewModel(

        HomeViewModel homeViewModel,

        INetworkDiagnosticsService diagnosticsService,

        ConfigStore configStore,

        StrategyTestCoordinator strategyTest)

    {

        _homeViewModel = homeViewModel;

        _diagnosticsService = diagnosticsService;

        _configStore = configStore;

        _strategyTest = strategyTest;

    }



    public StrategyTestCoordinator StrategyTest => _strategyTest;



    public ObservableCollection<PingResultViewModel> PingResults { get; } = [];



    [ObservableProperty]

    private bool _isPinging;



    [RelayCommand(CanExecute = nameof(CanRunPing))]

    private async Task RunPingAsync()

    {

        IsPinging = true;

        PingResults.Clear();



        try

        {

            var config = await _configStore.LoadAsync();

            var targets = DiagnosticTargetsCatalog.Resolve(config.PingTargets, config.UseExtendedTestTargets);

            var results = await _diagnosticsService.RunAsync(targets);



            foreach (var result in results)

                PingResults.Add(new PingResultViewModel(result));



            _homeViewModel.ReplacePingResults(PingResults);

        }

        finally

        {

            IsPinging = false;

            RunPingCommand.NotifyCanExecuteChanged();

        }

    }



    private bool CanRunPing() =>

        !IsPinging

        && !_strategyTest.IsRunning

        && !_homeViewModel.FixAccess.IsRunning;

}


