# Forms, grids and app navigation

Up: [SKILL.md](../SKILL.md) · See also: [layout](layout.md), [size classes](../../../docs/widgets-adaptive.md), [pages and back](../../../guide/motion.md), [widgets](widgets.md)

**Forms**: `Form::new(id).row(FormRow::field("Email", text_field).help(…).error(Option<…>).required(true))`:
labels beside the controls on a wide form, above on a compact one, by the form's own width; never branch on width.
`FormRow::field` takes a `FormControl` (the generic text field: the label names it, the error turns it red);
`FormRow::new` takes any other control ([widgets-form.md](../../../docs/widgets-form.md)).

**Grids**: `AutoGrid::min_col("cards", px(240.)).children(cards)` fits as many equal columns as its own width
holds (one at least); never compute columns from the window ([widgets-grid.md](../../../docs/widgets-grid.md)).

**App navigation**: `NavigationShell::new("app", self.place).destination(NavigationDestination::new("inbox",
"Inbox", "mail", |_, _| inbox())).on_change(…)` shows a bottom tab bar, a rail or a sidebar by window size class;
each destination's content scrolls itself. Mount it in `Root` from `parallax::run`, not inside `parallax::app`
([widgets-navigation-shell.md](../../../docs/widgets-navigation-shell.md)).

**Moving the window**: `WindowDragArea::new("top")` around your own title bar moves the window on every desktop and leaves buttons and
fields in it their presses; never call `start_window_move` or check the OS. The `Scaffold`'s own bar is one already;
`.background_moves_window(true)` adds its bare background ([window chrome](../../../docs/widgets-scaffold-chrome.md)).

**Tab bar**: give a `Scaffold` a `TabBar` as `.bottom_bar(..)`. By itself it floats over the page as smoked glass, icons only, the
chosen icon filled, at the bottom of a narrow window and at the side of one from 600 px; don't add padding for it, the Scaffold
leaves the room (elsewhere `bar.over(|room, _, _| page)`). `.shrink_on_scroll(&scroll)`, `.labels(true)`, `badge`, `dot()`;
`.layout(TabBarLayout::{Bottom, Side, WideRail(..)})` fixes the form; `theme.material.tab_bar` or `.material(..)` is what it is made
of; `theme.size.nav.tab_bar_shape = TabBarShape::Docked` is the bar from edge to edge. Give icons as `icon("house")`: a picture of
your own cannot fill, so add `.selected_icon(..)` ([widgets-tab-bar.md](../../../docs/widgets-tab-bar.md)).

**Pages with addresses** (links, the web's address bar and back, pages kept when the phone ends the app): one enum, one
`PageTable` of `PageRow::new("/notes/{id}", values → Option<Page>, page → Option<PageValues>)`, `.over(..)` for the page under it;
`parallax::router::open_router(config, |_, _| None, window, cx)`, then draw `router.read(cx).navigator()` and move with `push`,
`replace`, `go`, `pop`. `redirect` for sign-in, `restore` to come back; never a secret in `PageState`. A few pages and no links: a
`Navigator` alone is simpler ([router.md](../../../docs/router.md), [example](../../../examples/router/src/lib.rs)).
