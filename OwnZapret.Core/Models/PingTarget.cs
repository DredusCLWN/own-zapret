namespace OwnZapret.Core.Models;

public sealed class PingTarget
{
    public string Name { get; set; } = "";
    public string Host { get; set; } = "";
    public int Port { get; set; } = 443;
}
