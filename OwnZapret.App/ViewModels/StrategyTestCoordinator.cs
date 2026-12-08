using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using OwnZapret.App.Services;
using OwnZapret.Core.Process;
using OwnZapret.Core.Strategy;

namespace OwnZapret.App.ViewModels;

public sealed partial class StrategyTestCoordinator : ObservableObject
{
    private readonly IBestPresetService _bestPresetService;
    private readonly Func<IProfileActivationService> _profileActivation;
    private readonly ZapretBenchmarkGuard _guard;

    private CancellationTokenSource? _operationCts;

    public StrategyTestCoordinator(
        IBestPresetService bestPresetService,
        Func<IProfileActivationService> profileActivation,
        ZapretBenchmarkGuard guard)
    {
        _bestPresetService = bestPresetService;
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
    private string? _recommendedProfile;

    [RelayCommand(CanExecute = nameof(CanCancel))]
    public void Cancel()
    {
        _operationCts?.Cancel();
        Status = "Остановка…";
        CancelCommand.NotifyCanExecuteChanged();
    }

    private bool CanCancel() => IsRunning;

    [RelayCommand(CanExecute = nameof(CanRun))]
    public async Task RunAsync()
    {
        if (!_guard.TryEnter(ZapretBenchmarkOperation.StrategyTest))
        {
            Status = "Сначала дождитесь завершения другой операции.";
            return;
        }

        IsRunning = true;
        RecommendedProfile = null;
        Status = "Подготовка…";
        Progress = 0;
        Log.Clear();
        _operationCts = new CancellationTokenSource();
        RunCommand.NotifyCanExecuteChanged();
        CancelCommand.NotifyCanExecuteChanged();

        var guardActive = true;

        var progress = new Progress<BestPresetProgress>(p =>
        {
            var dispatcher = System.Windows.Application.Current.Dispatcher;
            if (dispatcher.CheckAccess())
            {
                ApplyProgress(p);
                return;
            }

            dispatcher.BeginInvoke(ApplyProgress, p);
        });

        void ApplyProgress(BestPresetProgress p)
        {
            Status = $"[{p.CurrentIndex}/{p.TotalCount}] {p.Profile.DisplayName}: {p.Status}";
            Progress = p.TotalCount > 0 ? (double)p.CurrentIndex / p.TotalCount * 100 : 0;
            if (!string.IsNullOrWhiteSpace(p.LogLine))
                Log.Add(p.LogLine);
        }

        try
        {
            if (!ProcessElevation.IsRunningAsAdmin())
            {
                var answer = System.Windows.MessageBox.Show(
                    "Тест стратегий требует прав администратора один раз.\n\n" +
                    "Перезапустить Own Zapret от имени администратора?",
                    "Own Zapret",
                    System.Windows.MessageBoxButton.YesNo,
                    System.Windows.MessageBoxImage.Question);

                if (answer == System.Windows.MessageBoxResult.Yes && ProcessElevation.TryRestartElevated())
                {
                    System.Windows.Application.Current.Shutdown();
                    return;
                }

                Status = "Нужны права администратора (Start-OwnZapret.bat).";
                return;
            }

            Log.Add("Старт теста general-профилей (цели из настроек, TCP + HTTP)…");
            var result = await _bestPresetService.FindBestAsync(progress, _operationCts.Token);

            if (!string.IsNullOrEmpty(result.Error))
            {
                Status = result.Error;
                Log.Add(result.Error);
                return;
            }

            if (result.Best is null)
            {
                Status = "Ни один пресет не прошёл пинг.";
                Log.Add("Подходящий пресет не найден.");
                return;
            }

            RecommendedProfile = result.Best.Profile.DisplayName;
            if (result.Best.HasTimeouts)
            {
                Log.Add($"★ Выбран {RecommendedProfile} (все успешные варианты с таймаутами — взят лучший из них).");
            }
            else
            {
                Log.Add($"★ Лучший: {RecommendedProfile} (без таймаутов)");
            }

            // Снимаем guard до включения — иначе HomeViewModel игнорирует Active и кнопка «Включить» залипает.
            if (guardActive)
            {
                _guard.Exit(ZapretBenchmarkOperation.StrategyTest);
                guardActive = false;
            }

            Status = "Включаем лучший пресет…";
            await _profileActivation().EnableProfileAsync(result.Best.Profile, _operationCts.Token);
            Status = $"Готово. Активен: {RecommendedProfile}";
            Log.Add("Профиль включён.");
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
                _guard.Exit(ZapretBenchmarkOperation.StrategyTest);
            RunCommand.NotifyCanExecuteChanged();
            CancelCommand.NotifyCanExecuteChanged();
        }
    }

    private bool CanRun() =>
        !IsRunning && _guard.Active == ZapretBenchmarkOperation.None;
}
