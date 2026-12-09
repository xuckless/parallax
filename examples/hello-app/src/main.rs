//! Desktop and iOS entry point. Android and the web start from `lib.rs`.

fn main() -> Result<(), parallax::Error> {
    parallax::app("Hello", hello_app::Hello::new)
}
