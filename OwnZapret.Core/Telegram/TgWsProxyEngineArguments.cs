using System.Text;
using System.Text.Json;

namespace OwnZapret.Core.Telegram;

internal static class TgWsProxyEngineArguments
{
    public static string Build(string dataDir)
    {
        var configPath = Path.Combine(dataDir, "config.json");
        if (!File.Exists(configPath))
            throw new InvalidOperationException("config.json не найден для Telegram-прокси.");

        using var doc = JsonDocument.Parse(File.ReadAllText(configPath));
        var root = doc.RootElement;

        var host = root.TryGetProperty("host", out var h) ? h.GetString() ?? "127.0.0.1" : "127.0.0.1";
        var port = root.TryGetProperty("port", out var p) ? p.GetInt32() : 1443;
        var secret = root.TryGetProperty("secret", out var s) ? s.GetString() ?? "" : "";
        var verbose = root.TryGetProperty("verbose", out var v) && v.GetBoolean();
        var bufKb = root.TryGetProperty("buf_kb", out var b) ? b.GetInt32() : 256;
        var poolSize = root.TryGetProperty("pool_size", out var ps) ? ps.GetInt32() : 4;
        var logMaxMb = root.TryGetProperty("log_max_mb", out var lm) ? lm.GetDouble() : 5.0;
        var cfProxy = !root.TryGetProperty("cfproxy", out var cf) || cf.GetBoolean();

        var logFile = Path.Combine(dataDir, "proxy.log");
        var args = new StringBuilder();
        Append(args, "--host", host);
        Append(args, "--port", port.ToString());
        Append(args, "--secret", secret);
        Append(args, "--buf-kb", bufKb.ToString());
        Append(args, "--pool-size", poolSize.ToString());
        Append(args, "--log-file", logFile);
        Append(args, "--log-max-mb", logMaxMb.ToString("0.##", System.Globalization.CultureInfo.InvariantCulture));

        if (root.TryGetProperty("dc_ip", out var dcList) && dcList.ValueKind == JsonValueKind.Array)
        {
            foreach (var item in dcList.EnumerateArray())
            {
                var dc = item.GetString();
                if (!string.IsNullOrWhiteSpace(dc))
                    Append(args, "--dc-ip", dc);
            }
        }

        if (!cfProxy)
            args.Append(" --no-cfproxy");

        AppendDomainList(args, "--cfproxy-domain", root, "cfproxy_user_domain");
        AppendDomainList(args, "--cfproxy-worker-domain", root, "cfproxy_worker_domain");

        if (verbose)
            args.Append(" -v");

        return args.ToString().Trim();
    }

    private static void AppendDomainList(StringBuilder args, string flag, JsonElement root, string propertyName)
    {
        if (!root.TryGetProperty(propertyName, out var list) || list.ValueKind != JsonValueKind.Array)
            return;

        foreach (var item in list.EnumerateArray())
        {
            var domain = item.GetString();
            if (!string.IsNullOrWhiteSpace(domain))
                Append(args, flag, domain);
        }
    }

    private static void Append(StringBuilder args, string flag, string value)
    {
        if (args.Length > 0)
            args.Append(' ');

        args.Append(flag);
        args.Append(' ');
        args.Append(Quote(value));
    }

    private static string Quote(string value)
    {
        if (value.Length == 0)
            return "\"\"";

        if (!value.Any(c => char.IsWhiteSpace(c) || c is '"' or '\\'))
            return value;

        return '"' + value.Replace("\\", "\\\\").Replace("\"", "\\\"") + '"';
    }
}
