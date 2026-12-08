using OwnZapret.Core.Configuration;

using OwnZapret.Core.Models;

using OwnZapret.Core.Ping;

using OwnZapret.Core.Process;

using OwnZapret.Core.Profiles;

using OwnZapret.Core.Strategy;



namespace OwnZapret.Core.Diagnostics;



public sealed class FixAccessProgress

{

    public required string Phase { get; init; }



    public required string Message { get; init; }



    public double Percent { get; init; }

}



public sealed class FixAccessResult

{

    public ZapretProfile? EnabledProfile { get; init; }



    public string? EnabledProfileName { get; init; }



    public IReadOnlyList<string> Warnings { get; init; } = [];



    public string? Error { get; init; }



    public bool Succeeded =>

        EnabledProfile is not null

        && string.IsNullOrEmpty(Error);

}



public interface IFixAccessService

{

    Task<FixAccessResult> RunAsync(

        IProgress<FixAccessProgress>? progress = null,

        CancellationToken ct = default);

}



public sealed class FixAccessService : IFixAccessService

{

    private readonly ConfigStore _configStore;

    private readonly IUserBypassListService _bypassLists;

    private readonly IHostsUpdateService _hostsUpdate;

    private readonly IBestPresetService _bestPresetService;

    private readonly IZapretProcessService _processService;



    public FixAccessService(

        ConfigStore configStore,

        IUserBypassListService bypassLists,

        IHostsUpdateService hostsUpdate,

        IBestPresetService bestPresetService,

        IZapretProcessService processService)

    {

        _configStore = configStore;

        _bypassLists = bypassLists;

        _hostsUpdate = hostsUpdate;

        _bestPresetService = bestPresetService;

        _processService = processService;

    }



    public async Task<FixAccessResult> RunAsync(

        IProgress<FixAccessProgress>? progress = null,

        CancellationToken ct = default)

    {

        if (!ProcessElevation.IsRunningAsAdmin())

            return new FixAccessResult { Error = "Нужны права администратора." };



        var warnings = new List<string>();



        Report(progress, "lists", "Проверка списков обхода…", 8);

        await _bypassLists.EnsureMainListAsync().ConfigureAwait(false);

        var ipsetRestored = await _bypassLists.EnsureIpsetAllAsync().ConfigureAwait(false);

        if (ipsetRestored)

            warnings.Add("ipset-all был восстановлен — перезапустите пресет для применения.");



        Report(progress, "hosts", "Проверка hosts…", 18);

        var hosts = await _hostsUpdate.CheckAndApplyAsync(ct).ConfigureAwait(false);

        if (!hosts.Succeeded && !hosts.WasUpToDate)

            warnings.Add(hosts.Message);

        else if (hosts.Applied)

            warnings.Add(hosts.Message);



        Report(progress, "test", "Подбор лучшего пресета…", 28);



        var presetProgress = new Progress<BestPresetProgress>(p =>

        {

            var percent = 28 + (p.TotalCount > 0 ? (double)p.CurrentIndex / p.TotalCount * 62 : 0);

            Report(progress, "test", $"[{p.CurrentIndex}/{p.TotalCount}] {p.Profile.DisplayName}: {p.Status}", percent);

        });



        var presetResult = await _bestPresetService.FindBestAsync(presetProgress, ct).ConfigureAwait(false);

        if (!string.IsNullOrEmpty(presetResult.Error))

        {

            return new FixAccessResult

            {

                Warnings = warnings,

                Error = presetResult.Error

            };

        }



        if (presetResult.Best is null)

        {

            return new FixAccessResult

            {

                Warnings = warnings,

                Error = "Подходящий пресет не найден."

            };

        }



        Report(progress, "enable", $"Включаем {presetResult.Best.Profile.DisplayName}…", 94);



        if (_processService.IsActive)

        {

            await _processService.StopAsync(ct, quickMode: true, benchmarkMode: true)

                .ConfigureAwait(false);

        }



        await _processService.StartAsync(

                presetResult.Best.Profile,

                elevate: false,

                ct,

                quickMode: true,

                benchmarkMode: true)

            .ConfigureAwait(false);



        if (_processService.State != ZapretState.Active)

        {

            return new FixAccessResult

            {

                Warnings = warnings,

                Error = $"Не удалось включить {presetResult.Best.Profile.DisplayName}."

            };

        }



        Report(progress, "done", "Готово.", 100);



        return new FixAccessResult

        {

            EnabledProfile = presetResult.Best.Profile,

            EnabledProfileName = presetResult.Best.Profile.DisplayName,

            Warnings = warnings

        };

    }



    private static void Report(

        IProgress<FixAccessProgress>? progress,

        string phase,

        string message,

        double percent)

    {

        progress?.Report(new FixAccessProgress

        {

            Phase = phase,

            Message = message,

            Percent = percent

        });

    }

}


