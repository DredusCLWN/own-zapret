using System.Diagnostics;
using SysProcess = System.Diagnostics.Process;

namespace OwnZapret.Core.Process;

internal static class HiddenProcessRunner
{
    public static SysProcess StartHidden(string fileName, string arguments, string workingDirectory)
    {
        var psi = new ProcessStartInfo(fileName, arguments)
        {
            WorkingDirectory = workingDirectory,
            UseShellExecute = false,
            CreateNoWindow = true,
            WindowStyle = ProcessWindowStyle.Hidden
        };

        return SysProcess.Start(psi)
            ?? throw new InvalidOperationException($"Не удалось запустить {fileName}.");
    }

    public static void StartHiddenElevated(string fileName, string arguments, string workingDirectory)
    {
        var psi = ProcessElevation.CreateElevatedStartInfo(fileName, arguments, workingDirectory);
        _ = SysProcess.Start(psi)
            ?? throw new InvalidOperationException($"Не удалось запустить {fileName} с правами администратора.");
    }

    public static void TryKillWinwsElevated(string workingDirectory)
    {
        try
        {
            StartHiddenElevated("taskkill.exe", "/F /IM winws.exe", workingDirectory);
        }
        catch
        {
            // Best-effort.
        }
    }
}
