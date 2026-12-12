# parallax-inlay-map

Maps in a Parallax app: MapKit, Google Maps, MapLibre. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

The person's place (`user_location`) needs the OS's location permission, which the app asks for. On Apple it declares
`NSLocationWhenInUseUsageDescription`, the sentence the OS shows, under `[package.metadata.parallax.apple.info_plist]` in
its `Cargo.toml`.
