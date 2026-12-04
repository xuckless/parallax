// The WinUI 3 reference app (docs/refapps.md). Our own file, Apache-2.0.
using Microsoft.UI.Xaml;

namespace ParallaxRefApp;

public sealed partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();
        Title = "Parallax Gallery";
    }
}
