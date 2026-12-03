//! Desktop and iOS entry point. Android and the web start from lib.rs.

fn main() -> Result<(), parallax::parallax_platform::Error> {
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    parallax::run(|cx| {
        plugin_hello_example::launch(cx);
        plugin_hello_example::open_window(cx);
    })
}
