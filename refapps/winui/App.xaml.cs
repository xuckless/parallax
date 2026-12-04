// The WinUI 3 reference app (docs/refapps.md). Our own file, Apache-2.0.
using Microsoft.UI.Xaml;

namespace ParallaxRefApp;

public partial class App : Application
{
    private Window? window;

    public App() => InitializeComponent();

    /// `--appearance light|dark` (as the demo's launch option, scripts/presets-checks.py); none follows the system.
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var argv = Environment.GetCommandLineArgs();
        var at = Array.IndexOf(argv, "--appearance");
        var theme = at >= 0 && at + 1 < argv.Length ? argv[at + 1] : "";
        window = new MainWindow();
        if (window.Content is FrameworkElement root)
        {
            root.RequestedTheme = theme switch
            {
                "dark" => ElementTheme.Dark,
                "light" => ElementTheme.Light,
                _ => ElementTheme.Default,
            };
        }
        window.Activate();
    }
}
