//! The Feedback screen (docs/examples-widgets.md): toasts, a progress bar, both spinner looks, a skeleton and a badge,
//! every node named by a stable id for a11y/expected.json.

use std::time::Duration;

use parallax::gpui::{AnyElement, Context, FocusHandle, Window, div, prelude::*};
use parallax::widgets::{
    ActiveTheme, Badge, BadgeContent, Button, ButtonVariant, ProgressBar, Skeleton, SkeletonGroup,
    SkeletonShape, Spinner, SpinnerLook, Status, Toast, ToastTimeout, Toasts,
};

use crate::{Demo, screens::column};

/// The Feedback screen's state: the upload's progress, the unread count, and the first control's focus.
pub struct Feedback {
    uploaded: f32,
    unread: usize,
    pub(crate) first: FocusHandle,
}

impl Feedback {
    pub fn new(cx: &mut Context<Demo>) -> Self {
        Self {
            uploaded: 0.,
            unread: 3,
            first: cx.focus_handle().tab_stop(true),
        }
    }
}

/// A button named by `id` (its accessibility id too) running `press` on the demo's window.
fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .accessibility_id(id)
        .accessibility_label(label)
        .child(label)
}

/// Logs a toast call that found no `Root` (it cannot happen in the demo: its window's root is one).
fn shown<T>(result: Result<T, parallax::widgets::Error>) {
    if let Err(error) = result {
        log::error!("widgets: cannot show a toast: {error}");
    }
}

/// "Show toast" (an info toast, up until closed), "Show error" (a danger toast with Retry) and "Upload" (a loading toast that becomes
/// a success); "Step" adds a quarter to the upload bar; an endless bar, both spinner looks, a loading card's
/// skeleton; "Inbox" with an unread badge, which pressing clears.
pub fn feedback(demo: &Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let s = &demo.screens.feedback;
    let gap = cx.theme().size.overlay_padding;
    let toasts = div()
        .flex()
        .flex_wrap()
        .gap(gap)
        .child(
            button("toast-show", "Show toast")
                .variant(ButtonVariant::Primary)
                .track_focus(&s.first)
                .on_click(|_, window, cx| {
                    // Up until closed: the widget checks read it settled however slow the reader (idb takes
                    // 1.5-3.5 s a screen), and each check starts a fresh app.
                    let toast = Toast::new("Saved")
                        .id("toast-saved")
                        .description("The file is on this device.")
                        .status(Status::Info)
                        .timeout(ToastTimeout::Never);
                    shown(Toasts::show(window, cx, toast));
                }),
        )
        .child(
            button("toast-error", "Show error")
                .variant(ButtonVariant::Danger)
                .on_click(|_, window, cx| {
                    let toast = Toast::new("Upload failed")
                        .id("toast-failed")
                        .description("Check the connection.")
                        .status(Status::Danger)
                        .action("Retry", |_, _| log::info!("widgets: retry"));
                    shown(Toasts::show(window, cx, toast));
                }),
        )
        .child(button("toast-upload", "Upload").on_click(|_, window, cx| {
            let timer = cx.background_executor().timer(Duration::from_millis(600));
            shown(Toasts::promise(
                window,
                cx,
                Toast::new("Uploading").id("toast-upload-status"),
                async move {
                    timer.await;
                    Ok::<usize, ()>(3)
                },
                |files| Toast::new(format!("Uploaded {files} files")).status(Status::Success),
                |_| Toast::new("Upload failed").status(Status::Danger),
            ));
        }));
    let progress = div()
        .flex()
        .flex_col()
        .gap(gap)
        .child(
            div()
                .flex()
                .items_center()
                .gap(gap)
                .child(
                    div().flex_1().child(
                        ProgressBar::new("progress-upload")
                            .accessibility_id("progress-upload")
                            .accessibility_label("Upload")
                            .value(Some(s.uploaded)),
                    ),
                )
                .child(
                    button("progress-step", "Step").on_click(cx.listener(|demo, _, _, cx| {
                        let feedback = &mut demo.screens.feedback;
                        feedback.uploaded = (feedback.uploaded + 25.) % 125.;
                        cx.notify();
                    })),
                ),
        )
        .child(
            ProgressBar::new("progress-busy")
                .accessibility_id("progress-busy")
                .accessibility_label("Syncing"),
        );
    let spinners = div()
        .flex()
        .items_center()
        .gap(gap)
        .child(
            Spinner::new("spinner-circular")
                .accessibility_id("spinner-circular")
                .accessibility_label("Loading")
                .look(SpinnerLook::Circular),
        )
        .child(
            Spinner::new("spinner-spokes")
                .accessibility_id("spinner-spokes")
                .accessibility_label("Refreshing")
                .look(SpinnerLook::Spokes),
        );
    let skeleton = SkeletonGroup::new("skeleton-card")
        .accessibility_id("skeleton-card")
        .accessibility_label("Loading profile")
        .flex_row()
        .gap(gap)
        .child(Skeleton::new("skeleton-avatar").shape(SkeletonShape::Circle))
        .child(
            div()
                .flex_1()
                .child(Skeleton::new("skeleton-text").shape(SkeletonShape::Text { lines: 2 })),
        );
    let unread = s.unread;
    let inbox = Badge::new(
        "badge-inbox-badge",
        BadgeContent::Count(unread),
        button("badge-inbox", "Inbox").on_click(cx.listener(|demo, _, _, cx| {
            demo.screens.feedback.unread = 0;
            cx.notify();
        })),
    )
    .accessibility_label(format!("{unread} unread"));
    column(
        "screen-feedback",
        "Toast, Progress, Spinner, Skeleton and Badge",
        cx,
    )
    .child(toasts)
    .child(progress)
    .child(spinners)
    .child(skeleton)
    .child(div().flex().child(inbox))
    .into_any_element()
}
