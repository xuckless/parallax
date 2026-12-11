//! Tailwind's variant prefixes (`data-[state=open]:`, `md:`, `dark:`, `motion-reduce:`) as builder methods on any GPUI
//! element (docs/plugin-style.md). Each is one `.when` over a value Parallax already has: the widget [`State`]s the
//! author holds, the window's [`SizeClass`], the theme's [`Appearance`], the theme's reduce-motion setting against the
//! OS. Closures run in call order on the same element, so a later variant wins where two set a field, as later
//! utilities do in Tailwind.
//!
//! Not here, because GPUI already has them under the same names: `hover:` `.hover`, `active:` `.active`,
//! `focus:` `.focus`, `focus-visible:` `.focus_visible`, `focus-within:` `.in_focus`, `group-hover:` `.group_hover`,
//! `group-active:` `.group_active`. `aria-*:` is `.when(flag, f)` over the flag the author has. `group-focus:` and
//! `peer-*:` are not supported: GPUI resolves group styles from hover and press hitboxes only, and a sibling's state is
//! not readable while this element is built.

use parallax::gpui::{App, Window, prelude::FluentBuilder};
use parallax::widgets::{ActiveTheme, Appearance, SizeClass, State};

/// Tailwind's variants on every GPUI element (`Div`, `Stateful<Div>`, `Svg`, widgets). `use parallax_style::variants::VariantsExt;`.
pub trait VariantsExt: FluentBuilder + Sized {
    /// `data-[state=open]:…`: applies `f` while `states` (the element's current widget states, as Tailwind reads its
    /// `data-state` attribute) holds `state`.
    ///
    /// ```ignore
    /// // <div class="data-[state=open]:bg-accent" data-state={open ? "open" : "closed"}>
    /// div().data(State::Open, &states, |s| s.bg(theme.colors.accent))
    /// ```
    fn data(self, state: State, states: &[State], f: impl FnOnce(Self) -> Self) -> Self {
        self.when(states.contains(&state), f)
    }

    /// `md:…` / `lg:…`: applies `f` when the window's width is in size class `from` or wider, as Tailwind's min-width
    /// breakpoints do (`Medium` ≈ `md:` at 600 px, `Expanded` ≈ `lg:` at 840 px; `Compact` always applies).
    ///
    /// ```ignore
    /// // <div class="flex-col md:flex-row">
    /// div().flex_col().at(SizeClass::Medium, window, |s| s.flex_row())
    /// ```
    fn at(self, from: SizeClass, window: &Window, f: impl FnOnce(Self) -> Self) -> Self {
        // SizeClass is declared narrowest first, so its discriminant orders the classes by width.
        self.when(SizeClass::of_window(window) as u8 >= from as u8, f)
    }

    /// `dark:…`: applies `f` while the active theme is dark (the theme follows the OS through
    /// `Theme::sync_system_appearance`, or the app's own choice, as Tailwind's `class` strategy).
    ///
    /// ```ignore
    /// // <div class="bg-white dark:bg-black">
    /// div().bg(white()).dark(cx, |s| s.bg(black()))
    /// ```
    fn dark(self, cx: &App, f: impl FnOnce(Self) -> Self) -> Self {
        self.when(cx.theme().appearance == Appearance::Dark, f)
    }

    /// `light:…`: applies `f` while the active theme is light.
    ///
    /// ```ignore
    /// div().light(cx, |s| s.shadow_md())
    /// ```
    fn light(self, cx: &App, f: impl FnOnce(Self) -> Self) -> Self {
        self.when(cx.theme().appearance == Appearance::Light, f)
    }

    /// `motion-reduce:…`: applies `f` when motion is reduced (the theme's `motion.reduce_motion` against the OS
    /// setting, the rule every widget follows).
    ///
    /// ```ignore
    /// // <div class="animate-spin motion-reduce:animate-none">
    /// spinner.motion_reduce(cx, |s| s.opacity(0.6))
    /// ```
    fn motion_reduce(self, cx: &App, f: impl FnOnce(Self) -> Self) -> Self {
        self.when(
            cx.theme().motion.reduce_motion.resolve(cx.reduce_motion()),
            f,
        )
    }

    /// `motion-safe:…`: applies `f` only when motion is not reduced.
    ///
    /// ```ignore
    /// // <div class="motion-safe:hover:-translate-y-1">
    /// card.motion_safe(cx, |s| s.hover(|h| h.shadow_lg()))
    /// ```
    fn motion_safe(self, cx: &App, f: impl FnOnce(Self) -> Self) -> Self {
        self.when(
            !cx.theme().motion.reduce_motion.resolve(cx.reduce_motion()),
            f,
        )
    }
}

impl<T: FluentBuilder> VariantsExt for T {}
