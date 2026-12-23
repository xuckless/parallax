# parallax-animated-svg

SVG drawings styled and animated by CSS in a Parallax app: the markup and the style sheet a web page uses, drawn by GPUI
at any size, without a web view.

```rust
let sheet = Stylesheet::parse(include_str!("bird.css"));
let around = Surroundings::new(cx).inside(".card:hover")?;
let bird = Arc::new(Drawing::parse(include_str!("bird.svg"), &sheet, &around)?);

// in render
animated_svg("bird", bird.clone()).size(px(120.)).label("A bird walking")
```

Try it: `cargo run -p parallax-animated-svg-example`. What it reads, what it doesn't, and how it works:
[docs/animated-svg.md](../../docs/animated-svg.md).

| `parallax-animated-svg` | `parallax` | Rust |
|---|---|---|
| 0.10 | 0.10 | 1.100 |
