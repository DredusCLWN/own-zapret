using System.Diagnostics;
using System.Security.Principal;
using SysProcess = System.Diagnostics.Process;

namespace OwnZapret.Core.Process;

public static class ProcessElevation
{
    public const string AdminRelaunchArgument = "--ownzapret-admin";

    public static ProcessStartInfo CreateElevatedStartInfo(
        string fileName, string arguments, string workingDirectory)
    {
        return new ProcessStartInfo
        {
            FileName = fileName,
            Arguments = arguments,
            WorkingDirectory = workingDirectory,
            UseShellExecute = true,
            Verb = "runas",
            CreateNoWindow = true
        };
    }

    /// <summary>Для перезапуска GUI-приложения (без CreateNoWindow).</summary>
    public static ProcessStartInfo CreateElevatedGuiStartInfo(
        string fileName, string arguments, string workingDirectory)
    {
        return new ProcessStartInfo
        {
            FileName = fileName,
            Arguments = arguments,
            WorkingDirectory = workingDirectory,
            UseShellExecute = true,
            Verb = "runas"
        };
    }

    public static bool IsRunningAsAdmin()
    {
        using var identity = WindowsIdentity.GetCurrent();
        var principal = new WindowsPrincipal(identity);
        return principal.IsInRole(WindowsBuiltInRole.Administrator);
    }

    public static bool TryRestartElevated(string? arguments = null)
    {
        var exePath = Environment.ProcessPath;
        if (string.IsNullOrEmpty(exePath))
            return false;

        var workDir = Path.GetDirectoryName(exePath) ?? Environment.CurrentDirectory;
        var args = string.IsNullOrWhiteSpace(arguments)
            ? AdminRelaunchArgument
            : $"{arguments} {AdminRelaunchArgument}";

        try
        {
            SysProcess.Start(CreateElevatedGuiStartInfo(exePath, args, workDir));
            return true;
        }
        catch (System.ComponentModel.Win32Exception)
        {
            return false;
        }
    }
}
