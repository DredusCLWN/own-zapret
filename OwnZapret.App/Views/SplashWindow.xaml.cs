using System.Windows.Threading;
using OwnZapret.App.Services;
using Wpf.Ui.Appearance;
using Wpf.Ui.Controls;

namespace OwnZapret.App.Views;

public partial class SplashWindow : FluentWindow
{
    private DispatcherTimer? _statusTimer;

    public SplashWindow(bool earlyMode = false)
    {
        InitializeComponent();

        if (earlyMode)
        {
            ShowInTaskbar = true;
            StartEarlyStatusPolling();
        }
    }

    public void SetStatus(string text) => StatusText.Text = text;

    private void StartEarlyStatusPolling()
    {
        ApplyStatusCode(EarlySplash.ReadStatusCode());

        _statusTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(200) };
        _statusTimer.Tick += (_, _) =>
        {
            var code = EarlySplash.ReadStatusCode();
            if (code is EarlySplash.CodeDismiss)
            {
                Close();
                return;
            }

            ApplyStatusCode(code);
        };
        _statusTimer.Start();
    }

    private void ApplyStatusCode(string? code)
    {
        if (code is EarlySplash.CodeDismiss)
            return;

        SetStatus(EarlySplash.ResolveStatusText(code));
    }

    protected override void OnClosed(EventArgs e)
    {
        _statusTimer?.Stop();
        base.OnClosed(e);
    }
}
