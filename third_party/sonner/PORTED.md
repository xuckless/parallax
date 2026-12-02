# Behaviour ported from Sonner

Sonner ([emilkowalski/sonner](https://github.com/emilkowalski/sonner)) is MIT (see `LICENSE` here); `parallax-widgets`
ships it as `LICENSE-SONNER`. Every file that ports or adapts Sonner's code or rules gets one row, with what it left
out (AGENTS.md porting rules 3, 4, 10 and 11 apply as for Flutter). Pinned commit:
`8e4662b39255120b62138312058f5d77c0139a5e`. When it moves, diff each row's file between the pinned commit and the
new one and port the fixes.

| Sonner path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `src/index.tsx` (`Toast`: pause while `expanded`, `interacting` or `isDocumentHidden`; `TOAST_LIFETIME`, `VISIBLE_TOASTS_AMOUNT`), `src/state.ts` (`create`: an id already shown updates in place; `promise`) | `8e4662b` | `crates/widgets/src/toast.rs`, `crates/widgets/src/toast/manager.rs` | port (rules) | the React rendering, rich colours and themes (theme rows), the swipe threshold (Flutter's `Dismissible` rule instead), the `alt+T` hotkey (F6 by default, the owner's choice), `toast.custom` JSX (a content slot), `invert`, `richColors`, `offset` per breakpoint |
