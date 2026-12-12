# parallax-inlay-camera

The camera in a Parallax app: preview, photos and code scanning. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

The OS asks the person for the camera when it is first used; refused, `camera_failed` says so. On Apple the app declares
`NSCameraUsageDescription`, the sentence the OS shows, under `[package.metadata.parallax.apple.info_plist]` in its
`Cargo.toml` (iOS ends an app that uses the camera without one), and a Mac app signed for the hardened runtime adds the
`com.apple.security.device.camera` entitlement (`[macos] entitlements` in `parallax.toml`).

On Android this crate declares `CAMERA`; the app still asks the person.
