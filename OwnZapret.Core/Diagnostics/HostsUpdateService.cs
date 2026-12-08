using OwnZapret.Core.Process;
using OwnZapret.Core.Security;

namespace OwnZapret.Core.Diagnostics;

public sealed class HostsUpdateResult
{
    public bool Succeeded { get; init; }

    public bool WasUpToDate { get; init; }

    public bool Applied { get; init; }

    public string Message { get; init; } = "";
}

public interface IHostsUpdateService
{
    Task<HostsUpdateResult> CheckAndApplyAsync(CancellationToken ct = default);
}

public sealed class HostsUpdateService : IHostsUpdateService
{
    private const string HostsUrl =
        "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/refs/heads/main/.service/hosts";

    private const string MarkerStart = "# OwnZapret zapret-hosts-start";
    private const string MarkerEnd = "# OwnZapret zapret-hosts-end";

    public async Task<HostsUpdateResult> CheckAndApplyAsync(CancellationToken ct = default)
    {
        var hostsPath = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.System),
            "drivers", "etc", "hosts");

        if (!OperatingSystem.IsWindows())
        {
            return new HostsUpdateResult
            {
                Succeeded = false,
                Message = "Обновление hosts поддерживается только в Windows."
            };
        }

        string remoteText;
        try
        {
            using var client = new HttpClient { Timeout = TimeSpan.FromSeconds(20) };
            client.DefaultRequestHeaders.TryAddWithoutValidation("User-Agent", "OwnZapret/1.0");
            remoteText = await client.GetStringAsync(HostsUrl, ct).ConfigureAwait(false);
            if (remoteText.Length < 20)
                throw new InvalidOperationException("Скачанный hosts слишком мал.");
        }
        catch (Exception ex)
        {
            return new HostsUpdateResult
            {
                Succeeded = false,
                Message = $"Не удалось скачать hosts: {ex.Message}"
            };
        }

        var remoteLines = remoteText
            .Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Where(l => !string.IsNullOrWhiteSpace(l))
            .ToList();

        if (remoteLines.Count == 0)
        {
            return new HostsUpdateResult
            {
                Succeeded = false,
                Message = "Скачанный hosts пуст."
            };
        }

        var current = File.Exists(hostsPath)
            ? await File.ReadAllTextAsync(hostsPath, ct).ConfigureAwait(false)
            : string.Empty;

        if (ContainsBlock(current, remoteLines[0], remoteLines[^1]))
        {
            return new HostsUpdateResult
            {
                Succeeded = true,
                WasUpToDate = true,
                Message = "Hosts уже актуален."
            };
        }

        if (!ProcessElevation.IsRunningAsAdmin())
        {
            return new HostsUpdateResult
            {
                Succeeded = false,
                Message = "Для обновления hosts нужны права администратора."
            };
        }

        try
        {
            var cleaned = RemoveMarkedBlock(current);
            var block = string.Join(Environment.NewLine, remoteLines);
            var merged = string.IsNullOrWhiteSpace(cleaned)
                ? $"{MarkerStart}{Environment.NewLine}{block}{Environment.NewLine}{MarkerEnd}{Environment.NewLine}"
                : $"{cleaned.TrimEnd()}{Environment.NewLine}{Environment.NewLine}{MarkerStart}{Environment.NewLine}{block}{Environment.NewLine}{MarkerEnd}{Environment.NewLine}";

            await File.WriteAllTextAsync(hostsPath, merged, ct).ConfigureAwait(false);
            return new HostsUpdateResult
            {
                Succeeded = true,
                Applied = true,
                Message = "Hosts обновлён автоматически."
            };
        }
        catch (Exception ex)
        {
            return new HostsUpdateResult
            {
                Succeeded = false,
                Message = $"Не удалось записать hosts: {ex.Message}"
            };
        }
    }

    private static bool ContainsBlock(string current, string firstLine, string lastLine) =>
        current.Contains(firstLine, StringComparison.Ordinal)
        && current.Contains(lastLine, StringComparison.Ordinal);

    private static string RemoveMarkedBlock(string current)
    {
        var start = current.IndexOf(MarkerStart, StringComparison.Ordinal);
        if (start < 0)
            return current;

        var end = current.IndexOf(MarkerEnd, start, StringComparison.Ordinal);
        if (end < 0)
            return current;

        end += MarkerEnd.Length;
        return current.Remove(start, end - start);
    }
}
