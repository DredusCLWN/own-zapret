using OwnZapret.Core.Models;

namespace OwnZapret.App.Helpers;

public static class ZapretStateHelper
{
    public static string ToDisplayText(ZapretState state) => state switch
    {
        ZapretState.Stopped => "Отключено",
        ZapretState.Starting => "Подключение…",
        ZapretState.Active => "Активно",
        ZapretState.Stopping => "Отключение…",
        ZapretState.Error => "Ошибка",
        _ => state.ToString()
    };

    public static bool IsRunning(ZapretState state) =>
        state is ZapretState.Starting or ZapretState.Active or ZapretState.Stopping;
}
