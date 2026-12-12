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
