# parallax-inlay-map

Maps in a Parallax app: MapKit, Google Maps, MapLibre. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

The person's place (`show_user_location`) needs the OS's location permission, which the app asks for. On Apple it
declares `NSLocationWhenInUseUsageDescription`, the sentence the OS shows, under
`[package.metadata.parallax.apple.info_plist]` in its `Cargo.toml`.

On Android the app gives Google Maps its API key, in the XML file its `[package.metadata.parallax.android]`
`application` names; without one the map breaks and the log says so. The location permission is the app's to declare
too.

```xml
<meta-data android:name="com.google.android.geo.API_KEY" android:value="…" />
```

On the web the app brings MapLibre GL JS:
[inlay-media-web.md](https://github.com/xuckless/parallax/blob/main/docs/inlay-media-web.md).
