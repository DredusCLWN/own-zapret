using System.Collections.ObjectModel;

using CommunityToolkit.Mvvm.ComponentModel;

using CommunityToolkit.Mvvm.Input;

using OwnZapret.App.Services;

using OwnZapret.Core.Diagnostics;

using OwnZapret.Core.Process;



namespace OwnZapret.App.ViewModels;



public sealed partial class FixAccessCoordinator : ObservableObject

{

    private readonly IFixAccessService _fixAccessService;

    private readonly Func<IProfileActivationService> _profileActivation;

    private readonly ZapretBenchmarkGuard _guard;



    private CancellationTokenSource? _operationCts;



    public FixAccessCoordinator(

        IFixAccessService fixAccessService,

        Func<IProfileActivationService> profileActivation,

        ZapretBenchmarkGuard guard)

    {

        _fixAccessService = fixAccessService;

        _profileActivation = profileActivation;

        _guard = guard;

        _guard.StateChanged += () => RunCommand.NotifyCanExecuteChanged();

    }



    public ObservableCollection<string> Log { get; } = [];



    [ObservableProperty]

    [NotifyCanExecuteChangedFor(nameof(RunCommand))]

    [NotifyCanExecuteChangedFor(nameof(CancelCommand))]

    private bool _isRunning;



    [ObservableProperty]

    private string _status = "";



    [ObservableProperty]

    private double _progress;



    [ObservableProperty]

    private string? _summary;



    [RelayCommand(CanExecute = nameof(CanCancel))]

    public void Cancel()

    {

        _operationCts?.Cancel();

        Status = "Остановка…";

    }



    private bool CanCancel() => IsRunning;



    [RelayCommand(CanExecute = nameof(CanRun))]

    public async Task RunAsync()

    {

        if (!_guard.TryEnter(ZapretBenchmarkOperation.FixAccess))

        {

            Status = "Дождитесь завершения другой операции.";

            return;

        }



        IsRunning = true;

        Status = "Подготовка…";

        Progress = 0;

        Summary = null;

        Log.Clear();

        _operationCts = new CancellationTokenSource();

        var guardActive = true;



        var progress = new Progress<FixAccessProgress>(p =>

        {

            var d = System.Windows.Application.Current.Dispatcher;

            if (d.CheckAccess())

                Apply(p);

            else

                d.BeginInvoke(Apply, p);

        });



        void Apply(FixAccessProgress p)

        {

            Status = p.Message;

            Progress = p.Percent;

            if (!string.IsNullOrWhiteSpace(p.Message))

                Log.Add(p.Message);

        }



        try

        {

            if (!ProcessElevation.IsRunningAsAdmin())

            {

                var answer = System.Windows.MessageBox.Show(

                    "«Починить доступ» требует прав администратора.\n\nПерезапустить от администратора?",

                    "Own Zapret",

                    System.Windows.MessageBoxButton.YesNo,

                    System.Windows.MessageBoxImage.Question);



                if (answer == System.Windows.MessageBoxResult.Yes && ProcessElevation.TryRestartElevated())

                {

                    System.Windows.Application.Current.Shutdown();

                    return;

                }



                Status = "Нужны права администратора.";

                return;

            }



            Log.Add("Старт: списки → hosts → подбор пресета → включение.");

            var result = await _fixAccessService.RunAsync(progress, _operationCts.Token);



            foreach (var warning in result.Warnings)

                Log.Add($"⚠ {warning}");



            if (!string.IsNullOrEmpty(result.Error))

            {

                Status = result.Error;

                Log.Add(result.Error);

                return;

            }



            if (result.EnabledProfileName is not null)

            {

                Summary = $"Пресет: {result.EnabledProfileName}";

                Log.Add(Summary);

            }



            if (guardActive)

            {

                _guard.Exit(ZapretBenchmarkOperation.FixAccess);

                guardActive = false;

            }



            if (result.EnabledProfile is not null)

                await _profileActivation().EnableProfileAsync(result.EnabledProfile, _operationCts.Token);



            Status = Summary ?? "Готово.";

        }

        catch (OperationCanceledException)

        {

            Status = "Отменено";

            Log.Add("Отменено.");

        }

        catch (Exception ex)

        {

            Status = $"Ошибка: {ex.Message}";

            Log.Add(ex.Message);

        }

        finally

        {

            IsRunning = false;

            Progress = 100;

            _operationCts?.Dispose();

            _operationCts = null;

            if (guardActive)

                _guard.Exit(ZapretBenchmarkOperation.FixAccess);

            RunCommand.NotifyCanExecuteChanged();

            CancelCommand.NotifyCanExecuteChanged();

        }

    }



    private bool CanRun() =>

        !IsRunning && _guard.Active == ZapretBenchmarkOperation.None;

}


