// A release build on Windows is a GUI program: no console window beside it (a debug build keeps stderr).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> Result<(), parallax::Error> {
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    {
        let filter = env_logger::Env::default().default_filter_or("info");
        let logger = env_logger::Builder::from_env(filter).build();
        let level = logger.filter();
        // The only logger there is, so this can't fail.
        let _ = parallax::set_logger(Box::new(logger), level);
    }
    parallax::run(|cx| {
        {{crate}}::launch(cx);
        {{crate}}::open_window(cx);
    })
}
