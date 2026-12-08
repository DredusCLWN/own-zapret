using CommunityToolkit.Mvvm.ComponentModel;
using OwnZapret.App.Helpers;
using OwnZapret.Core.Models;

namespace OwnZapret.App.ViewModels;

public partial class PingResultViewModel : ObservableObject
{
    public PingResultViewModel(TargetDiagnosticResult diagnostic)
    {
        Name = diagnostic.Target.Name;
        Host = diagnostic.Target.Host;
        Success = DiagnosticFormatter.IsSidebarOk(diagnostic);
        LatencyMs = DiagnosticFormatter.GetSidebarLatencyMs(diagnostic);
        Error = diagnostic.Reachability.Error;
        DisplayText = DiagnosticFormatter.FormatSidebar(diagnostic);
        DetailText = DiagnosticFormatter.FormatSummary(diagnostic);
    }

    public string Name { get; }

    public string Host { get; }

    public bool Success { get; }

    public int? LatencyMs { get; }

    public string? Error { get; }

    public string DisplayText { get; }

    public string DetailText { get; }

    public string StatusGlyph => Success ? "✓" : "—";
}
