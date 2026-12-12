//! Desktop and iOS entry point. Android and the web start from `lib.rs`.

fn main() -> Result<(), parallax::Error> {
    parallax::app("Wheel", inlay_wheel::Order::new)
}
