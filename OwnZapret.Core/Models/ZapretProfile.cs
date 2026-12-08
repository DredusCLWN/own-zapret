namespace OwnZapret.Core.Models;

public sealed class ZapretProfile
{
    public required string FileName { get; init; }
    public required string FullPath { get; init; }
    public bool IsUserGenerated { get; init; }
    public string DisplayName => Path.GetFileNameWithoutExtension(FileName);
}
