using OwnZapret.Core.Paths;

namespace OwnZapret.Core.Update;

public static class BundledFlowsealBootstrap
{
    public static bool IsAvailable()
    {
        foreach (var source in GetCandidateRoots())
        {
            if (File.Exists(Path.Combine(source, "bin", "winws.exe")))
                return true;
        }

        return false;
    }

    public static bool TryInstall(AppPaths paths)
    {
        paths.EnsureCreated();

        foreach (var source in GetCandidateRoots())
        {
            if (!File.Exists(Path.Combine(source, "bin", "winws.exe")))
                continue;

            CopyDirectory(source, paths.ZapretDir);
            return File.Exists(Path.Combine(paths.BinDir, "winws.exe"));
        }

        return false;
    }

    private static IEnumerable<string> GetCandidateRoots()
    {
        var baseDir = AppContext.BaseDirectory.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);

        yield return Path.Combine(baseDir, "flowseal");
        yield return Path.GetFullPath(Path.Combine(baseDir, "..", "flowseal"));
    }

    private static void CopyDirectory(string sourceDir, string destinationDir)
    {
        Directory.CreateDirectory(destinationDir);

        foreach (var file in Directory.EnumerateFiles(sourceDir))
        {
            var destination = Path.Combine(destinationDir, Path.GetFileName(file));
            File.Copy(file, destination, overwrite: true);
        }

        foreach (var subdir in Directory.EnumerateDirectories(sourceDir))
        {
            var destinationSubdir = Path.Combine(destinationDir, Path.GetFileName(subdir));
            CopyDirectory(subdir, destinationSubdir);
        }
    }
}
