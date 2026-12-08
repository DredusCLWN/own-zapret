using System.IO;
using System.Text;

namespace OwnZapret.App.Services;

public static class EarlySplash
{
    public const string DismissEventName = "Global\\OwnZapret_SplashDismiss_v1";

    public const string CodeDismiss = "DISMISS";
    public const string CodeStart = "START";
    public const string CodeBuild = "BUILD";
    public const string CodeUac = "UAC";

    public static string StatusFilePath =>
        Path.Combine(Path.GetTempPath(), "OwnZapret-splash-status.txt");

    private static readonly UTF8Encoding Utf8 = new(encoderShouldEmitUTF8Identifier: false);

    public static string ResolveStatusText(string? code) => code switch
    {
        CodeDismiss => CodeDismiss,
        CodeStart => "Запуск Own Zapret…",
        CodeBuild => "Сборка проекта…",
        CodeUac => "Подтвердите запрос UAC…",
        null or "" => "Запуск Own Zapret…",
        _ => code
    };

    public static void Dismiss()
    {
        try
        {
            using var dismiss = EventWaitHandle.OpenExisting(DismissEventName);
            dismiss.Set();
        }
        catch
        {
            // No early splash running.
        }

        WriteStatusCode(CodeDismiss);
    }

    public static void WriteStatusCode(string code)
    {
        try
        {
            File.WriteAllText(StatusFilePath, code, Utf8);
        }
        catch
        {
            // Best-effort.
        }
    }

    public static string? ReadStatusCode()
    {
        try
        {
            if (!File.Exists(StatusFilePath))
                return null;

            return File.ReadAllText(StatusFilePath, Utf8).Trim();
        }
        catch
        {
            return null;
        }
    }
}
