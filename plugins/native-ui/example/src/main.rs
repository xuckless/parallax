//! Desktop and iOS entry point. Android and the web start from lib.rs.

fn main() -> Result<(), parallax::platform::Error> {
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    parallax::run(|cx| {
        native_ui_example::launch(cx);
        native_ui_example::open_window(cx);
    })
}
