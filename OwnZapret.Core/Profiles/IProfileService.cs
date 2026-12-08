using OwnZapret.Core.Models;

namespace OwnZapret.Core.Profiles;

public interface IProfileService
{
    Task<IReadOnlyList<ZapretProfile>> DiscoverProfilesAsync(CancellationToken ct = default);
    IReadOnlyList<ZapretProfile> DiscoverProfiles();
    string GetWinwsCommandLine(ZapretProfile profile);
    void RegisterUserGenerated(string fileName);
}
