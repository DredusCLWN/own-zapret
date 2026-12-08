using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;

namespace OwnZapret.App.Helpers;

public static class WindowAnimationHelper
{
    public static void PlayPageEnter(FrameworkElement element)
    {
        element.Opacity = 0;
        element.RenderTransform = new TranslateTransform(0, 16);

        if (Application.Current.TryFindResource("PageFadeInStoryboard") is Storyboard storyboard)
        {
            var clone = storyboard.Clone();
            Storyboard.SetTarget(clone, element);
            clone.Begin();
            return;
        }

        element.BeginAnimation(UIElement.OpacityProperty,
            new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(320)));
    }

    public static void PlayWindowEnter(FrameworkElement element)
    {
        element.Opacity = 0;

        if (Application.Current.TryFindResource("WindowLoadStoryboard") is Storyboard storyboard)
        {
            var clone = storyboard.Clone();
            Storyboard.SetTarget(clone, element);
            clone.Begin();
            return;
        }

        element.BeginAnimation(UIElement.OpacityProperty,
            new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(350)));
    }
}
