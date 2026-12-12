# Recipes: enter and exit

Up: [SKILL.md](../SKILL.md) · See also: [CSS to Parallax](css-to-parallax.md), [press, hover, toggle, variants](recipes-state.md), [scroll-driven](recipes-scroll.md), [layout and shared elements](recipes-layout.md), [loops, numbers, keyframes](recipes-loops.md)

Each is a fragment of `render(&mut self, window, cx)`; `accent`, `surface`, `muted` are your theme colours, `ms(n)` is
`Duration::from_millis(n)`. Imports: [css-to-parallax.md](css-to-parallax.md).

```rust
// List stagger in: staggerChildren 40 ms, from 20 % below
div().flex_col().children(rows.animate_list("rows", Duration::ZERO)
    .fade_in().slide_y(0.2, 0.0).duration(DURATION_300).curve(EASE_OUT)
    .stagger_children(stagger(ms(40))))
// a grid from the centre: .stagger_children(stagger(ms(30)).from(StaggerFrom::Center).grid(4, 3))

// Modal enter with @starting-style (render it only while open)
div().id("dialog").p_6().rounded_xl().bg(surface).shadow_xl().opacity(1.).scale(1.)
    .transition(Props::OPACITY | Props::TRANSFORM, Timing::new(DURATION_200, EASE_OUT))
    .starting_style(|s| s.opacity(0.).scale(0.95))

// Modal enter and exit (AnimatePresence; shadcn's fade-in-0 zoom-in-95 duration-200)
Presence::new("dialogs", div().absolute().inset_0().flex().items_center().justify_center())
    .entering(Effects::new().animate_in(REST.fade(0).zoom(95)).duration(DURATION_200))
    .exiting(Effects::new().animate_out(REST.fade(0).zoom(95)))
    .children(self.open.then(|| (ElementId::from("dialog"),
        Rc::new(|_: &mut Window, _: &mut App| dialog_body().into_any_element()) as Builder)))

// Dropdown: animate-in fade-in zoom-in-95 slide-in-from-top-2 (render while open)
div().id("menu").rounded_md().shadow_md().bg(surface).children(menu_items)
    .animate("menu").animate_in(REST.fade(0).zoom(95).top(Shift::Spacing(2.)))
    .duration(DURATION_200).curve(EASE_OUT)

// Toasts sliding in from the right, out to the right
Presence::new("toasts", div().absolute().bottom_4().right_4().flex().flex_col().gap_2())
    .entering(Effects::new().animate_in(REST.right(Shift::Fraction(1.))).duration(DURATION_300).curve(EASE_OUT))
    .exiting(Effects::new().animate_out(REST.fade(0).right(Shift::Fraction(1.))))
    .children(self.toasts.iter().map(|&id| (ElementId::from(("toast", id)),
        Rc::new(move |_: &mut Window, _: &mut App| toast(id).into_any_element()) as Builder)))

// Drawer sliding in from the left
div().id("drawer").absolute().top_0().bottom_0().left_0().w(px(280.)).bg(surface).shadow_xl()
    .transition(Props::TRANSFORM, Spring::GENTLE)
    .translate_x(px(if self.drawer_open { 0. } else { -280. }))
```

Tips: an element needs `.id(..)` before `.transition(..)`, and `.transition(..)` goes after its other builder calls
(styles, `.scale`, `.translate_*`): what it returns takes only `.transition_delay` and `.starting_style`.
A chain replays when its id changes (`("shake", count)`). `Presence` needs keys and builders, not elements. Exact
names: the `pub` items in `plugins/style/src/` (repo).
