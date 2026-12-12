# parallax-inlay-camera

The camera in a Parallax app: preview, photos and code scanning. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

The app asks for the camera permission before it makes a `Camera`; without it `failed` says so. On Apple it declares
`NSCameraUsageDescription`, the sentence the OS shows, under `[package.metadata.parallax.apple.info_plist]` in its
`Cargo.toml` (iOS ends an app that asks without one), and a Mac app signed for the hardened runtime adds the
`com.apple.security.device.camera` entitlement (`[macos] entitlements` in `parallax.toml`).

On Android this crate declares `CAMERA`; the app still asks the person.
