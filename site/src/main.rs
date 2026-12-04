fn main() {
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    env_logger::init();

    if let Err(err) = parallax::run(|cx| {
        parallax_site::launch(cx);
        parallax_site::open_window(cx);
    }) {
        eprintln!("cannot start parallax-site: {err}");
    }
}
