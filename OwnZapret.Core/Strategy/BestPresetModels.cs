using OwnZapret.Core.Models;

namespace OwnZapret.Core.Strategy;

public sealed class BestPresetProgress
{
    public BestPresetProgress(
        ZapretProfile profile,
        string status,
        int currentIndex,
        int totalCount,
        string? logLine = null)
    {
        Profile = profile;
        Status = status;
        CurrentIndex = currentIndex;
        TotalCount = totalCount;
        LogLine = logLine;
    }

    public ZapretProfile Profile { get; }

    public string Status { get; }

    public int CurrentIndex { get; }

    public int TotalCount { get; }

    public string? LogLine { get; }
}

public sealed class PresetScore
{
    public PresetScore(ZapretProfile profile, IReadOnlyList<ReachabilityResult> checks)
    {
        Profile = profile;
        Checks = checks;
        HttpSuccessCount = checks.Count(c => c.HttpSuccess);
        TcpSuccessCount = checks.Count(c => c.TcpSuccess);
        TimeoutCount = checks.Count(c => c.HasTimeout);
        SuccessCount = checks.Count(c => c.IsBenchmarkOk);

        var latencies = checks
            .Where(c => c.IsBenchmarkOk && c.HttpLatencyMs.HasValue)
            .Select(c => c.HttpLatencyMs!.Value)
            .ToList();

        AverageLatencyMs = latencies.Count > 0
            ? latencies.Average()
            : null;
    }

    public ZapretProfile Profile { get; }

    public IReadOnlyList<ReachabilityResult> Checks { get; }

    public int HttpSuccessCount { get; }

    public int TcpSuccessCount { get; }

    public int TimeoutCount { get; }

    public int SuccessCount { get; }

    public bool HasTimeouts => TimeoutCount > 0;

    public double? AverageLatencyMs { get; }
}

public sealed class BestPresetResult
{
    private BestPresetResult(IReadOnlyList<PresetScore> scores, PresetScore? best, string? error = null)
    {
        Scores = scores;
        Best = best;
        Error = error;
    }

    public IReadOnlyList<PresetScore> Scores { get; }

    public PresetScore? Best { get; }

    public string? Error { get; }

    public bool AnySuccess => Scores.Any(s => s.SuccessCount > 0);

    public static BestPresetResult FromScores(IReadOnlyList<PresetScore> scores)
    {
        var ranked = scores
            .OrderByDescending(s => s.SuccessCount)
            .ThenBy(s => s.TimeoutCount)
            .ThenByDescending(s => s.TcpSuccessCount)
            .ThenBy(s => s.AverageLatencyMs ?? double.MaxValue)
            .ToList();

        // Пресет с таймаутами не выбираем, если есть альтернатива без них.
        var best = ranked.FirstOrDefault(s => s.SuccessCount > 0 && !s.HasTimeouts)
                   ?? ranked.FirstOrDefault(s => s.SuccessCount > 0);

        return new BestPresetResult(ranked, best);
    }

    public static BestPresetResult AdminRequired() =>
        new([], null, "Нужны права администратора. Настройки → «Перезапустить от администратора».");

    public static BestPresetResult NoProfiles() =>
        new([], null, "Нет профилей. Сначала загрузите zapret (Настройки → Проверить обновления).");

    public static BestPresetResult NoTargets() =>
        new([], null, "Добавьте цели пинга в Настройках.");
}
