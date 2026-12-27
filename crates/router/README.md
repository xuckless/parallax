# parallax-router

A typed router for [GPUI](https://www.gpui.rs) apps, part of [Parallax](https://github.com/xuckless/parallax): an app's
pages are one enum, a table of rows maps each address to a page and back, and links, the browser's address bar, back and
the pages brought back after the OS ended the app all go through it. It drives `parallax-motion`'s page stack.

Apps depend on the `parallax` facade, which re-exports this crate as `parallax::router`; see
[docs/router.md](https://github.com/xuckless/parallax/blob/main/docs/router.md).

Ports go_router's rules (BSD-3-Clause). See `NOTICE`.
