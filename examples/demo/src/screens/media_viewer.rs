//! Media: a post's photos, HDR photos, video and loops full screen on black, as X shows them. A Carousel pages
//! between the post's items (CarouselDots under them), each photo in a ZoomView (pinch, double tap, Ctrl + wheel),
//! drawn from the rendition for the screen's width with its BlurHash first (src/art.rs). Over it: close, the page
//! count and an HDR chip naming the encoding at the top; the ALT badge, the dots and the post's action row at the
//! bottom, each row over a scrim fading in from its edge. A tap on the media hides or shows that chrome; ALT shows
//! the picture's description.
//!
//! nav.rs builds it with `new` (keep its signature) and pushes it over the whole window, side bar and tab bar
//! included, with the Zoom page transition. Its own Scaffold gives it the window's frame where the app draws one
//! (a client-decorated window's corners and title bar) and keeps its chrome clear of the safe area, on black.
//! Close, Escape and the platform's back pop it.

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, Corners, Entity, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, Window, black, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::motion::Spring;
use parallax::prelude::ImplicitExt as _;
use parallax::widgets::{
    Carousel, CarouselDots, CarouselEvent, CarouselState, Scaffold, Text, WindowChrome, ZoomView,
};

use crate::art::{self, Encoding, Fit, Picture};
use crate::data::{Media, PostId};
use crate::nav;
use crate::post::{self, Size};
use crate::state::Paraphrase;
use crate::theme::Palette;

/// What shows over the media.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Chrome {
    /// Close, count, dots and actions.
    Shown,
    /// Only the media (a tap brought it here).
    Hidden,
    /// The chrome and the shown picture's description.
    Alt,
}

/// What a tap on the media does to the chrome. To change a transition: its row.
const ON_TAP: [(Chrome, Chrome); 3] = [
    (Chrome::Shown, Chrome::Hidden),
    (Chrome::Hidden, Chrome::Shown),
    (Chrome::Alt, Chrome::Shown),
];

/// The names of the HDR encodings on the chip.
fn encoding_name(encoding: Encoding) -> &'static str {
    match encoding {
        Encoding::AvifPq => "HDR · AVIF PQ",
        Encoding::UltraHdr => "HDR · Ultra HDR",
        Encoding::Avif | Encoding::Webp | Encoding::Original => "",
    }
}

pub struct MediaViewer {
    pub app: Entity<Paraphrase>,
    pub post: PostId,
    pub index: usize,
    pages: Entity<CarouselState>,
    chrome: Chrome,
}

impl MediaViewer {
    pub fn new(
        app: Entity<Paraphrase>,
        post: PostId,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        let pages = cx.new(|cx| {
            let mut state = CarouselState::new(cx);
            // Before the first render the page is kept as given (no slide).
            state.scroll_to(index, Spring::SNAPPY, cx);
            state
        });
        // CarouselEvent may grow; only a page change matters here.
        cx.subscribe(&pages, |viewer, _, event, cx| {
            if let CarouselEvent::PageChanged(page) = event {
                viewer.index = *page;
                cx.notify();
            }
        })
        .detach();
        MediaViewer {
            app,
            post,
            index,
            pages,
            chrome: Chrome::Shown,
        }
    }

    fn tap(&mut self, cx: &mut Context<Self>) {
        if let Some((_, next)) = ON_TAP.iter().find(|(from, _)| *from == self.chrome) {
            self.chrome = *next;
            cx.notify();
        }
    }

    /// One page: the item contained in the screen (letterboxed on black), photos zoomable.
    fn page(
        &self,
        index: usize,
        media: &Media,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let screen = window.viewport_size();
        let key = self.post * 8 + index;
        // Video and loops: the column's width at their aspect, never taller than the page.
        let framed = |aspect: f32, child: AnyElement| {
            div()
                .w_full()
                .max_h_full()
                .aspect_ratio(aspect)
                .child(child)
                .into_any_element()
        };
        let zoomed = |picture: &Picture, encoding: Encoding, window: &mut Window, cx: &mut App| {
            // Contained in the whole page (letterboxed on black), so a pinch anywhere zooms it; its rendition is
            // picked for the width it can draw at.
            let body = art::picture(
                ("viewer", key),
                picture,
                encoding,
                screen.width.min(screen.height * picture.aspect),
                Corners::default(),
                Fit::Contain,
                window,
                cx,
            );
            ZoomView::new(("zoom", key), body)
                .max_scale(4.)
                .accessibility_label(picture.alt)
                .size_full()
                .into_any_element()
        };
        let content = match media {
            Media::Image(picture) => zoomed(picture, Encoding::Avif, window, cx),
            Media::Hdr(picture, encoding) => zoomed(picture, *encoding, window, cx),
            Media::Video(clip) => framed(
                4. / 5.,
                crate::video::viewer(("viewer-video", key), clip, window, cx),
            ),
            Media::Motion(motion) => framed(16. / 9., art::motion(("viewer-loop", key), *motion)),
        };
        div()
            .id(("viewer-page", key))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(content)
            .on_click(cx.listener(|viewer, _, _, cx| viewer.tap(cx)))
            .into_any_element()
    }

    /// A round glyph button on the scrim.
    fn round(
        &self,
        id: &'static str,
        glyph: &'static str,
        label: &'static str,
        cx: &App,
    ) -> parallax::gpui::Stateful<parallax::gpui::Div> {
        let palette = Palette::of(cx);
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .size(px(36.))
            .rounded_full()
            .bg(palette.scrim)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(icon(glyph).size(px(20.)).color(palette.on_media))
    }
}

impl Render for MediaViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let post = store.post(self.post);
        let count = post.media.len();
        let index = self.index.min(count.saturating_sub(1));
        let pages: Vec<AnyElement> = post
            .media
            .iter()
            .enumerate()
            .map(|(i, media)| self.page(i, media, window, cx))
            .collect();
        let shown = post.media.get(index);
        let hdr = match shown {
            Some(Media::Hdr(_, encoding)) => Some(encoding_name(*encoding)),
            Some(Media::Image(_) | Media::Video(_) | Media::Motion(_)) | None => None,
        };
        let alt = match shown {
            Some(Media::Image(picture) | Media::Hdr(picture, _)) => Some(picture.alt),
            Some(Media::Video(_) | Media::Motion(_)) | None => None,
        };
        let visible = window.animated(
            ("viewer-chrome", self.post),
            if self.chrome == Chrome::Hidden {
                0f32
            } else {
                1.
            },
            Spring::SNAPPY,
            cx,
        );
        let close = {
            let app = self.app.clone();
            self.round("close", "x", "Close", cx)
                .on_click(move |_, window, cx| nav::back(&app, window, cx))
        };
        let chip = |text: String| {
            div()
                .px(px(8.))
                .py(px(3.))
                .rounded(px(6.))
                .bg(palette.scrim)
                .child(
                    Text::caption(text)
                        .font_weight(FontWeight::BOLD)
                        .text_color(palette.on_media),
                )
        };
        // X's scrims: the scrim colour fading out from the edge under each row of chrome, so it reads over a bright
        // photo; the padding past the row is the fade.
        let fade = |angle: f32| {
            linear_gradient(
                angle,
                linear_color_stop(palette.scrim, 0.),
                linear_color_stop(palette.scrim.opacity(0.), 1.),
            )
        };
        let top = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .px(px(12.))
            .pt(px(12.))
            .pb(px(40.))
            .bg(fade(180.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(close)
            .child(div().flex_1())
            .children(hdr.map(|name| chip(name.to_string())))
            .when(count > 1, |b| {
                b.child(chip(format!("{} / {count}", index + 1)))
            });
        let alt_badge = alt.map(|_| {
            div()
                .id("alt")
                .role(Role::Button)
                .aria_label("Image description")
                .px(px(6.))
                .py(px(2.))
                .rounded(px(4.))
                .bg(palette.scrim)
                .cursor_pointer()
                .child(
                    Text::caption("ALT")
                        .font_weight(FontWeight::BOLD)
                        .text_color(palette.on_media),
                )
                .on_click(cx.listener(|viewer, _, _, cx| {
                    viewer.chrome = match viewer.chrome {
                        Chrome::Alt => Chrome::Shown,
                        Chrome::Shown | Chrome::Hidden => Chrome::Alt,
                    };
                    cx.notify();
                }))
        });
        let description = alt.filter(|_| self.chrome == Chrome::Alt).map(|alt| {
            div()
                .mx(px(16.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(palette.scrim)
                .child(Text::body(alt).text_color(palette.on_media))
        });
        let bottom = div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .pt(px(48.))
            .pb(px(12.))
            .bg(fade(0.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .children(description)
            .child(
                div()
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .children(alt_badge)
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .justify_center()
                            // On the ground colour: the theme draws its dots for it, and the viewer is always black.
                            .when(count > 1, |d| {
                                d.child(
                                    div()
                                        .px(px(8.))
                                        .py(px(4.))
                                        .rounded_full()
                                        .bg(palette.ground.opacity(0.85))
                                        .child(CarouselDots::new(&self.pages)),
                                )
                            }),
                    )
                    .child(div().w(px(32.))),
            )
            .child(
                div()
                    .px(px(16.))
                    .max_w(px(600.))
                    .w_full()
                    .mx_auto()
                    .child(post::actions(
                        &self.app,
                        self.post,
                        Size::Row,
                        palette.on_media,
                        window,
                        cx,
                    )),
            );
        // Escape closes it, as X's viewer: focus is in it (the window stack's route focus lands on the carousel).
        let viewer = div()
            .id("viewer")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(black())
            .on_key_down(cx.listener(|viewer, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    nav::back(&viewer.app, window, cx);
                }
            }))
            .child(
                Carousel::new(("viewer-pages", self.post), &self.pages)
                    .accessibility_label("Media")
                    .size_full()
                    .children(pages),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .opacity(visible)
                    .when(self.chrome != Chrome::Hidden, |d| {
                        d.child(top).child(bottom)
                    })
                    .when(self.chrome == Chrome::Hidden, |d| d.invisible()),
            );
        // Black to the window's edges, under the safe area too; a window's own title bar (Linux) keeps the ground its
        // controls are drawn for.
        Scaffold::new("media")
            .fixed()
            .when(!WindowChrome::Native.draws_bar(window), |s| s.bg(black()))
            .child(viewer)
    }
}
