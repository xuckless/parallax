# parallax-inspect

What `cargo parallax inspect` and a running [Parallax](https://parallaxrs.dev/) app say to each other: the messages, the
loopback listener with its token, and (feature `app`, debug builds only) the app's side. Apps do not depend on it: run one
with `cargo parallax run <target> --inspect`, or turn on the `parallax` crate's `inspect` feature.

How it works: [docs/cli-inspect.md](https://github.com/xuckless/parallax/blob/main/docs/cli-inspect.md).
