//! Desktop and iOS entry point. Android and the web start from `lib.rs`.

#[cfg(not(any(target_os = "android", target_family = "wasm")))]
fn main() -> Result<(), parallax::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,router=info"))
        .init();
    parallax::app_fixed(router::TITLE, router::Notes::new)
}

#[cfg(any(target_os = "android", target_family = "wasm"))]
fn main() {}
