//! A slide-down reveal (GTK's revealer, as `AdwBanner` and `AdwExpanderRow` show their content): the content's own
//! height, measured, clipped from nothing to all of it, its bottom edge leading so it slides in from above. Shared by
//! [`Banner`](crate::Banner) and [`Expander`](crate::Expander).

use gpui::{
    AnyElement, App, ElementId, Entity, IntoElement, ParentElement as _, Pixels, Styled as _,
    Window, div, prelude::FluentBuilder as _,
};
use parallax_motion::Transition;

use crate::{ActiveTheme as _, measure::measure, toggle_control::ThumbMotion};

/// A reveal's state across frames: how far it is open (0 to 1) and the content's last measured height.
struct Reveal {
    amount: ThumbMotion,
    height: Option<Pixels>,
}

/// The reveal `id`, made as far open as `open` says.
fn state(id: ElementId, open: bool, window: &mut Window, cx: &mut App) -> Entity<Reveal> {
    let reduce = cx.theme().motion.reduce_motion;
    window.use_keyed_state(id, cx, |_, _| Reveal {
        amount: ThumbMotion::new(f32::from(u8::from(open)), reduce),
        height: None,
    })
}

/// `content` revealed as far as `open` has got on `transition` (at once under reduced motion); `None` once closed, so
/// hidden content leaves layout and the accessibility tree.
pub(crate) fn reveal(
    id: impl Into<ElementId>,
    open: bool,
    transition: Transition,
    content: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let target = f32::from(u8::from(open));
    let state = state(id.into(), open, window, cx);
    let (amount, height) = state.update(cx, |state, cx| {
        let amount = state.amount.sample(target, Some(transition), window, cx);
        (amount.clamp(0., 1.), state.height)
    });
    if amount <= 0. && !open {
        return None;
    }
    // Unmeasured content is laid out at no height first, so the reveal starts from its real height.
    let clip = match (amount >= 1., height) {
        (true, _) => None,
        (false, Some(height)) => Some(height * amount),
        (false, None) => Some(Pixels::ZERO),
    };
    // The words are gone before the edge gets to them and come once there is room: no line is cut in half.
    let shown = (amount * 2. - 1.).max(0.);
    let record = state.clone();
    Some(
        div()
            .flex()
            .flex_col()
            .justify_end()
            .overflow_hidden()
            .when_some(clip, |this, clip| this.h(clip))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .opacity(shown)
                    .child(content)
                    .child(measure(move |bounds, _, cx| {
                        record.update(cx, |state, _| {
                            let changed = state.height != Some(bounds.size.height);
                            state.height = Some(bounds.size.height);
                            changed
                        })
                    })),
            )
            .into_any_element(),
    )
}

/// A line under a control that comes and goes (a help line, an error): `build` draws `message`, its room opening and
/// closing with it so what is below moves instead of jumping. While it closes the last message shows.
pub(crate) fn reveal_message<M: Clone + 'static>(
    id: impl Into<ElementId>,
    message: Option<M>,
    transition: Transition,
    build: impl FnOnce(M) -> AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let id = id.into();
    let last = window.use_keyed_state((id.clone(), "last"), cx, |_, _| None::<M>);
    let open = message.is_some();
    // Made before there is a message to draw, so the first one opens from nothing too.
    state(id.clone(), open, window, cx);
    if open {
        last.update(cx, |last, _| last.clone_from(&message));
    }
    let content = build(last.read(cx).clone()?);
    let transition = match open {
        true => transition,
        false => cx.theme().motion.close.clone(),
    };
    reveal(id, open, transition, content, window, cx)
}
