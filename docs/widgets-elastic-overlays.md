# Elastic overlay widgets

The generic (neutral) popover, menu, dialog, tabs, tab bar, app bar, bottom app bar, navigation drawer and floating
toolbar. They sit next to the OS-look widgets of the same names (`<widget>/elastic.rs`) and share one core,
[overlays.rs](../crates/widgets/src/overlays.rs).

- **Motion** is a pure function of a fixed-step clock: [`Tween`](../crates/widgets/src/overlays.rs) (the owner's
  cubic-beziers, retargeting from the value on screen), `Presence` (body plus staggered details: Overlap), `Travel` (one
  indicator whose leading edge moves first and trailing edge a beat later), and springs only where a finger drives
  (the drawer, the app bar's title). Any time can be replayed.
- **Look** is data: each widget returns `Piece`s (bounds in device px, a `Look`, a colour `Tone`, a `Hit`); one painter
  draws them with theme roles. Icons come from parallax-icons ([icons.md](icons.md)), by name or as a morph pair ([overlays.rs](../crates/widgets/src/overlays.rs)).
- **Numbers** are fields: `<Widget>Metrics` / `<Widget>Tuning` derived from `OverlayBase`, in `theme.parts.<widget>`.
  Each model's `rules()` is its geometry table (value, formula, reason); the harness checks it on every frame.
- **Never resizes with state**: triggers, rows, tabs and bars are one box in every phase; only surfaces grow from their
  anchor and indicators stretch while they travel.
- **Turned back**: a move that is interrupted goes on from the speed it has (`Tween::go`). What lies on a menu's or a
  popover's surface fades before the surface's edge reaches it, so no word is cut.
- **Over the page** ([`ElasticOverlay`](../crates/widgets/src/overlays.rs)): a closed widget is as large as what opens it,
  and nothing on the page moves when it opens. A popover's or a menu's surface hangs from its trigger, on the side with
  room; a dialog sits in the middle of the window, a drawer along its start edge, a toolbar over its bottom edge, all clear
  of the system's bars and the keyboard. A dialog's and a drawer's scrim covers the window and takes every press.
  - Escape closes it, and a press outside too, except a toolbar: people press the text they format. Tab goes round an
    open dialog or drawer; it leaves a popover or a menu, which closes. The focus stays on the trigger; a surface the app opens itself takes the focus and gives it back.
  - A surface is never taller than the window less its margins (`theme.size.overlay_margin`), a popover's or a menu's than
    the roomier side of its trigger. Its content then scrolls inside, and the arrow keys and Tab bring their item into view.
  - `content.action` names what opens a dialog, a drawer or a toolbar, `content.items[0]` what opens a popover. Without
    an action there is no trigger: the app sends `Input::Open(true)`, a dialog or a drawer takes no room, and a toolbar is
    its own capsule where it is laid out. A finger also pulls a drawer out from the window's edge.
  - An app bar and a bottom app bar span their column; the app sends `Input::Scroll(y)` with its content's offset.
- Harness: [overlay_kind.rs](../crates/widget-harness/src/subjects/overlay_kind.rs), one subject over all nine
  (`widget-harness`, picker names Popover to Toolbar). The page around a widget there (a screen, a hint, sample rows) is
  the harness's (`ElasticOverlay::demo_page`); an app never sees it.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.12.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
