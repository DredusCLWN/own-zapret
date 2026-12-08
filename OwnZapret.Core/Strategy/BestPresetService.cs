using OwnZapret.Core.Configuration;

using OwnZapret.Core.Models;

using OwnZapret.Core.Ping;

using OwnZapret.Core.Process;

using OwnZapret.Core.Profiles;



namespace OwnZapret.Core.Strategy;



public sealed class BestPresetService : IBestPresetService

{

    private const int ScreenTcpTimeoutMs = 750;

    private const int ScreenHttpTimeoutMs = 3000;

    private const int FullTcpTimeoutMs = 850;

    private const int FullHttpTimeoutMs = 3500;

    private const int EarlyExitFailures = 3;

    private const int MaxConfirmCandidates = 5;



    private readonly IProfileService _profileService;

    private readonly IZapretProcessService _processService;

    private readonly IReachabilityService _reachabilityService;

    private readonly ConfigStore _configStore;



    public BestPresetService(

        IProfileService profileService,

        IZapretProcessService processService,

        IReachabilityService reachabilityService,

        ConfigStore configStore)

    {

        _profileService = profileService;

        _processService = processService;

        _reachabilityService = reachabilityService;

        _configStore = configStore;

    }



    public async Task<BestPresetResult> FindBestAsync(

        IProgress<BestPresetProgress>? progress = null,

        CancellationToken ct = default)

    {

        if (!ProcessElevation.IsRunningAsAdmin())

            return BestPresetResult.AdminRequired();



        var config = await _configStore.LoadAsync().ConfigureAwait(false);

        var screenTargets = DiagnosticTargetsCatalog.ResolveScreening(config.PingTargets);

        var fullTargets = DiagnosticTargetsCatalog.Resolve(config.PingTargets, config.UseExtendedTestTargets);



        if (fullTargets.Count == 0)

            return BestPresetResult.NoTargets();



        var profiles = _profileService.DiscoverProfiles()

            .Where(p => !p.IsUserGenerated)

            .ToList();



        if (profiles.Count == 0)

            return BestPresetResult.NoProfiles();



        var needsConfirm = NeedsFullConfirmation(screenTargets, fullTargets);

        var total = profiles.Count;

        var screenScores = new List<PresetScore>(total);



        if (_processService.IsActive)

        {

            await _processService.StopAsync(

                CancellationToken.None,

                quickMode: true,

                benchmarkMode: true).ConfigureAwait(false);

        }



        for (var i = 0; i < profiles.Count; i++)

        {

            ct.ThrowIfCancellationRequested();



            var profile = profiles[i];

            progress?.Report(new BestPresetProgress(profile, "Запуск…", i + 1, total));



            try

            {

                var score = await EvaluateProfileAsync(

                    profile,

                    screenTargets,

                    ScreenTcpTimeoutMs,

                    ScreenHttpTimeoutMs,

                    earlyExit: true,

                    progress,

                    i + 1,

                    total,

                    ct).ConfigureAwait(false);



                screenScores.Add(score);

            }

            finally

            {

                await _processService.StopAsync(

                        CancellationToken.None,

                        quickMode: true,

                        benchmarkMode: true)

                    .ConfigureAwait(false);

            }

        }



        if (!needsConfirm)

            return BestPresetResult.FromScores(screenScores);



        var candidates = SelectConfirmCandidates(screenScores);

        if (candidates.Count == 0)

            return BestPresetResult.FromScores(screenScores);



        var candidateSet = candidates.Select(c => c.Profile.FileName).ToHashSet(StringComparer.OrdinalIgnoreCase);

        var finalScores = new List<PresetScore>(total);



        for (var i = 0; i < screenScores.Count; i++)

        {

            ct.ThrowIfCancellationRequested();



            var screenScore = screenScores[i];

            if (!candidateSet.Contains(screenScore.Profile.FileName))

            {

                finalScores.Add(screenScore);

                continue;

            }



            progress?.Report(new BestPresetProgress(

                screenScore.Profile,

                "Полная проверка…",

                i + 1,

                total));



            try

            {

                var fullScore = await EvaluateProfileAsync(

                    screenScore.Profile,

                    fullTargets,

                    FullTcpTimeoutMs,

                    FullHttpTimeoutMs,

                    earlyExit: false,

                    progress,

                    i + 1,

                    total,

                    ct).ConfigureAwait(false);



                finalScores.Add(fullScore);

            }

            finally

            {

                await _processService.StopAsync(

                        CancellationToken.None,

                        quickMode: true,

                        benchmarkMode: true)

                    .ConfigureAwait(false);

            }

        }



        return BestPresetResult.FromScores(finalScores);

    }



    private async Task<PresetScore> EvaluateProfileAsync(

        ZapretProfile profile,

        IReadOnlyList<PingTarget> targets,

        int tcpTimeoutMs,

        int httpTimeoutMs,

        bool earlyExit,

        IProgress<BestPresetProgress>? progress,

        int currentIndex,

        int totalCount,

        CancellationToken ct)

    {

        await _processService.StartAsync(

            profile,

            elevate: false,

            ct,

            quickMode: true,

            benchmarkMode: true).ConfigureAwait(false);



        if (_processService.State != ZapretState.Active)

        {

            progress?.Report(new BestPresetProgress(

                profile,

                "Не запустился",

                currentIndex,

                totalCount,

                $"✗ {profile.DisplayName} — winws не стартовал"));

            return new PresetScore(profile, []);

        }



        progress?.Report(new BestPresetProgress(profile, "Проверка TCP+HTTP…", currentIndex, totalCount));



        IReadOnlyList<ReachabilityResult> checks = earlyExit

            ? await CheckWithEarlyExitAsync(targets, tcpTimeoutMs, httpTimeoutMs, ct).ConfigureAwait(false)

            : await _reachabilityService.CheckAllAsync(targets, tcpTimeoutMs, httpTimeoutMs, ct)

                .ConfigureAwait(false);



        var score = new PresetScore(profile, checks);

        var avg = score.AverageLatencyMs.HasValue

            ? $"{score.AverageLatencyMs:F0} мс"

            : "—";



        progress?.Report(new BestPresetProgress(

            profile,

            "Готово",

            currentIndex,

            totalCount,

            $"• {profile.DisplayName}: HTTP {score.HttpSuccessCount}/{targets.Count}, TCP {score.TcpSuccessCount}/{targets.Count}, таймауты {score.TimeoutCount}, ср. {avg}"));



        return score;

    }



    private async Task<IReadOnlyList<ReachabilityResult>> CheckWithEarlyExitAsync(

        IReadOnlyList<PingTarget> targets,

        int tcpTimeoutMs,

        int httpTimeoutMs,

        CancellationToken ct)

    {

        var checks = new List<ReachabilityResult>(targets.Count);

        var consecutiveFailures = 0;



        foreach (var target in targets)

        {

            ct.ThrowIfCancellationRequested();



            var result = await _reachabilityService.CheckOneAsync(target, tcpTimeoutMs, httpTimeoutMs, ct)

                .ConfigureAwait(false);

            checks.Add(result);



            if (result.IsBenchmarkOk)

                consecutiveFailures = 0;

            else

                consecutiveFailures++;



            if (consecutiveFailures >= EarlyExitFailures && checks.Count >= EarlyExitFailures)

                break;

        }



        return checks;

    }



    private static bool NeedsFullConfirmation(

        IReadOnlyList<PingTarget> screenTargets,

        IReadOnlyList<PingTarget> fullTargets)

    {

        if (fullTargets.Count > screenTargets.Count)

            return true;



        for (var i = 0; i < fullTargets.Count; i++)

        {

            if (!string.Equals(fullTargets[i].Host, screenTargets[i].Host, StringComparison.OrdinalIgnoreCase))

                return true;

        }



        return false;

    }



    private static List<PresetScore> SelectConfirmCandidates(IReadOnlyList<PresetScore> screenScores)

    {

        var ranked = screenScores

            .OrderByDescending(s => s.SuccessCount)

            .ThenBy(s => s.TimeoutCount)

            .ThenByDescending(s => s.TcpSuccessCount)

            .ThenBy(s => s.AverageLatencyMs ?? double.MaxValue)

            .ToList();



        var maxSuccess = ranked.FirstOrDefault()?.SuccessCount ?? 0;

        if (maxSuccess == 0)

            return [];



        return ranked

            .Where(s => s.SuccessCount >= maxSuccess - 1 && s.SuccessCount > 0)

            .Take(MaxConfirmCandidates)

            .ToList();

    }

}


