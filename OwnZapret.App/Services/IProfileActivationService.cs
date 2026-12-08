using OwnZapret.Core.Models;

namespace OwnZapret.App.Services;

public interface IProfileActivationService
{
    Task EnableProfileAsync(ZapretProfile profile, CancellationToken ct = default);
}
