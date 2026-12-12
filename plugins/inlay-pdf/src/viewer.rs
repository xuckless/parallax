//! A PDF viewer on PDFium, for targets whose OS has none to embed: pages under each other, scrolled, zoomed and
//! selected in, drawn as one picture of what the view shows. Knows no OS: [`Order`]s in, pictures and events out. It
//! runs on a thread of its own, since PDFium can take long over a page; what comes in meanwhile is drawn together.

use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::Receiver;

use parallax::gpui::SharedString;
use parallax_inlay::{Emitter, ScrollRoom};
use pdfium_render::prelude::{
    PdfAction, PdfBitmap, PdfBitmapFormat, PdfDocument, PdfPage, PdfPageText, PdfPoints,
    PdfRenderConfig, Pdfium, PdfiumError, PdfiumInternalError,
};

/// `pdf_view`'s events, in the spec's order.
mod say {
    pub const OPENED: u16 = 0;
    pub const PAGE: u16 = 1;
    pub const LINK: u16 = 2;
    pub const FAILED: u16 = 3;
}

/// `pdf_view`'s props, in the spec's order.
mod bit {
    pub const PATH: u64 = 1;
    pub const PASSWORD: u64 = 1 << 1;
    pub const PAGE: u64 = 1 << 2;
}

/// What the viewer hears. Lengths and places are device px from the view's top left.
pub enum Order {
    Props(u64, Box<crate::PdfView>),
    /// And the window's scale.
    Size([u32; 2], f64),
    /// By so much, towards the end of the document.
    Scroll([f64; 2]),
    /// By a factor, about a place.
    Zoom(f64, [f64; 2]),
    /// The first button, at its nth click; true extends the selection.
    Press([f64; 2], usize, bool),
    Drag([f64; 2]),
    Release([f64; 2]),
    Key(Key),
}

#[derive(Clone, Copy)]
pub enum Key {
    /// Lines across and down.
    Lines([f64; 2]),
    /// Views down.
    Views(f64),
    Start,
    End,
    Zoom(f64),
    /// The pages as wide as the view.
    Fit,
    SelectAll,
    Copy,
}

/// Between pages and around them, and a line, in px of the window's scale.
const GAP: f64 = 8.;
const LINE: f64 = 40.;
/// Of the width that fits.
const ZOOM: RangeInclusive<f64> = 0.25..=8.;
/// How far a press may move and still click a link, in px of the window's scale.
const SLOP: f64 = 4.;
/// How far from a character the pointer may be and still select it, in points.
const REACH: f32 = 12.;
/// Behind the pages, and what the selection multiplies: blue, green, red, unused.
const BACKGROUND: [u8; 4] = [0xe0, 0xe0, 0xe0, 0xff];
const SELECTION: [u16; 4] = [255, 214, 168, 255];

/// PDFium keeps its state in the process and can be loaded only once, so this holds the one library there is (or why
/// there is none) as long as the process runs. Never changed after that.
static PDFIUM: OnceLock<Result<Pdfium, String>> = OnceLock::new();

/// The library beside the app's executable. On Windows only there, so that nobody else's is loaded; on Linux the system's
/// is next.
fn pdfium() -> Result<&'static Pdfium, String> {
    PDFIUM
        .get_or_init(|| {
            let mut path: PathBuf =
                std::env::current_exe().map_err(|error| format!("no executable path: {error}"))?;
            path.set_file_name(Pdfium::pdfium_platform_library_name());
            let library = Pdfium::bind_to_library(&path);
            #[cfg(target_os = "linux")]
            let library = library.or_else(|_| Pdfium::bind_to_system_library());
            library
                .map(Pdfium::new)
                .map_err(|error| format!("no PDFium at {}: {error:?}", path.display()))
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Draws the document into 32-bit BGRA rows of a size with `draw`, hands text to the clipboard with `copy` and says in
/// `room` which ways it can scroll, until `orders` closes.
pub fn run(
    emitter: Emitter,
    orders: &Receiver<Order>,
    room: &ScrollRoom,
    mut draw: impl FnMut(&[u8], [u32; 2]),
    copy: impl Fn(String),
) {
    let mut viewer = Viewer {
        emitter,
        copy,
        props: crate::PdfView::new(""),
        size: [0; 2],
        scale: 1.,
        open: None,
    };
    let mut pixels = Vec::new();
    while let Ok(first) = orders.recv() {
        for order in std::iter::once(first).chain(std::iter::from_fn(|| orders.try_recv().ok())) {
            viewer.hear(order);
        }
        room.set(viewer.open.as_ref().map_or(0, Open::room));
        if let Some(open) = &mut viewer.open
            && viewer.size.iter().all(|length| *length > 0)
        {
            match open.paint(&mut pixels, viewer.size) {
                Ok(()) => draw(&pixels, viewer.size),
                Err(error) => log::error!("inlay-pdf: cannot draw the page: {error:?}"),
            }
        }
    }
}

struct Viewer<C> {
    emitter: Emitter,
    copy: C,
    props: crate::PdfView,
    size: [u32; 2],
    scale: f64,
    open: Option<Open>,
}

impl<C: Fn(String)> Viewer<C> {
    fn hear(&mut self, order: Order) {
        match order {
            Order::Props(mask, props) => {
                self.props = *props;
                if mask & (bit::PATH | bit::PASSWORD) != 0 {
                    self.load();
                } else if mask & bit::PAGE != 0
                    && let Some(open) = &mut self.open
                {
                    open.go_to(self.props.page);
                }
                return;
            }
            Order::Size(size, scale) => {
                (self.size, self.scale) = (size, scale);
                if let Some(open) = &mut self.open {
                    open.fit(size, scale);
                }
                return;
            }
            _ => {}
        }
        let Some(open) = &mut self.open else {
            return;
        };
        let page = open.page;
        let done = match order {
            Order::Scroll(by) => {
                open.scroll_by(by);
                Ok(())
            }
            Order::Zoom(by, at) => {
                open.zoom_to(open.zoom * by, at);
                Ok(())
            }
            Order::Press(at, clicks, extend) => open.press(at, clicks, extend),
            Order::Drag(at) => open.drag(at),
            Order::Release(at) => open.release(at).map(|link| {
                if let Some(link) = link {
                    self.emitter.say(say::LINK, &SharedString::from(link));
                }
            }),
            Order::Key(Key::Copy) => open.selected().map(|text| {
                if let Some(text) = text {
                    (self.copy)(text);
                }
            }),
            Order::Key(key) => open.key(key),
            Order::Props(..) | Order::Size(..) => Ok(()),
        };
        if let Err(error) = done {
            log::warn!("inlay-pdf: {error:?}");
        }
        if open.page != page {
            self.emitter.say(say::PAGE, &(open.page as i32));
        }
    }

    fn load(&mut self) {
        // The last one closes first.
        self.open = None;
        if self.props.path.is_empty() {
            return;
        }
        let opened = pdfium().and_then(|pdfium| {
            let password = self.props.password.as_deref();
            pdfium
                .load_pdf_from_file(self.props.path.as_ref(), password)
                .and_then(Open::new)
                .map_err(|error| match error {
                    PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
                        "the document needs another password".into()
                    }
                    error => format!("cannot open the document: {error:?}"),
                })
        });
        match opened {
            Ok(mut open) => {
                open.fit(self.size, self.scale);
                open.go_to(self.props.page);
                self.emitter.say(say::OPENED, &(open.sizes.len() as i32));
                self.open = Some(open);
            }
            Err(why) => self.emitter.say(say::FAILED, &SharedString::from(why)),
        }
    }
}

/// A character: its page, and its place in the page's text.
type End = (usize, usize);

/// An open document and how it is looked at.
struct Open {
    /// The pages in view, parsed. Before `document`, which must outlive them.
    pages: Vec<(usize, PdfPage<'static>)>,
    document: PdfDocument<'static>,
    /// Each page's size and the heights above it, in points.
    sizes: Vec<[f64; 2]>,
    above: Vec<f64>,
    widest: f64,
    view: [f64; 2],
    scale: f64,
    /// Of the width that fits.
    zoom: f64,
    /// The view's top left in the document, in device px.
    scroll: [f64; 2],
    page: usize,
    /// Where the button went down, and the character there, while it is.
    pressed: Option<([f64; 2], Option<End>)>,
    /// Where it started and where it ends, in whichever order.
    selection: Option<[End; 2]>,
}

impl Open {
    fn new(document: PdfDocument<'static>) -> Result<Self, PdfiumError> {
        let sizes: Vec<[f64; 2]> = document
            .pages()
            .page_sizes()?
            .iter()
            .map(|size| [size.width(), size.height()].map(|length| f64::from(length.value)))
            .collect();
        let above = sizes
            .iter()
            .scan(0., |above, [_, height]| {
                let here = *above;
                *above += height;
                Some(here)
            })
            .collect();
        let widest = sizes.iter().map(|[width, _]| *width).fold(1., f64::max);
        Ok(Self {
            pages: Vec::new(),
            document,
            sizes,
            above,
            widest,
            view: [1.; 2],
            scale: 1.,
            zoom: 1.,
            scroll: [0.; 2],
            page: 0,
            pressed: None,
            selection: None,
        })
    }

    fn gap(&self) -> f64 {
        GAP * self.scale
    }

    /// Device px in a point.
    fn unit(&self) -> f64 {
        let fits = (self.view[0] - 2. * self.gap()).max(1.) / self.widest;
        fits * self.zoom
    }

    /// A page's top left in the document.
    fn origin(&self, page: usize) -> [f64; 2] {
        let width = self.content()[0];
        [
            (width - self.sizes[page][0] * self.unit()) / 2.,
            self.above[page] * self.unit() + self.gap() * (page + 1) as f64,
        ]
    }

    fn content(&self) -> [f64; 2] {
        let height = self.above.last().zip(self.sizes.last());
        let points = height.map_or(0., |(above, [_, last])| above + last);
        [
            (self.widest * self.unit() + 2. * self.gap()).max(self.view[0]),
            points * self.unit() + self.gap() * (self.sizes.len() + 1) as f64,
        ]
    }

    /// The page at a height in the document, or the one above the gap there.
    fn page_at(&self, y: f64) -> usize {
        (0..self.sizes.len())
            .rev()
            .find(|page| self.origin(*page)[1] <= y)
            .unwrap_or(0)
    }

    /// What is at a place in the view: the page, and points from its top left.
    fn spot(&self, at: [f64; 2]) -> (usize, [f64; 2]) {
        let place = [0, 1].map(|axis| self.scroll[axis] + at[axis]);
        let page = self.page_at(place[1]);
        let origin = self.origin(page);
        (
            page,
            [0, 1].map(|axis| (place[axis] - origin[axis]) / self.unit()),
        )
    }

    /// Scrolls so that a spot is at a place in the view.
    fn hold(&mut self, (page, points): (usize, [f64; 2]), at: [f64; 2]) {
        if page < self.sizes.len() {
            let origin = self.origin(page);
            self.scroll = [0, 1].map(|axis| origin[axis] + points[axis] * self.unit() - at[axis]);
        }
        self.scroll_by([0.; 2]);
    }

    /// `ScrollRoom`'s edges. Less than a pixel is none.
    fn room(&self) -> u8 {
        let content = self.content();
        let [left, top] = self.scroll;
        let [right, bottom] =
            [0, 1].map(|axis| content[axis] - self.view[axis] - self.scroll[axis]);
        [top, bottom, left, right]
            .iter()
            .rev()
            .fold(0, |edges, room| edges << 1 | u8::from(*room >= 1.))
    }

    fn scroll_by(&mut self, by: [f64; 2]) {
        let content = self.content();
        self.scroll = [0, 1].map(|axis| {
            let end = (content[axis] - self.view[axis]).max(0.);
            (self.scroll[axis] + by[axis]).clamp(0., end)
        });
        self.page = self.page_at(self.scroll[1] + self.view[1] / 2.);
    }

    fn fit(&mut self, size: [u32; 2], scale: f64) {
        // Under the gap, which keeps its size while the pages change theirs.
        let top = (!self.sizes.is_empty()).then(|| self.spot([0., self.gap()]));
        self.view = size.map(f64::from);
        self.scale = scale;
        if let Some(top) = top {
            self.hold(top, [0., self.gap()]);
        }
    }

    fn zoom_to(&mut self, zoom: f64, at: [f64; 2]) {
        if self.sizes.is_empty() {
            return;
        }
        let spot = self.spot(at);
        // A NaN leaves it as it was.
        self.zoom = match zoom.is_nan() {
            true => self.zoom,
            false => zoom.clamp(*ZOOM.start(), *ZOOM.end()),
        };
        self.hold(spot, at);
    }

    fn go_to(&mut self, page: i32) {
        let page = (page.max(0) as usize).min(self.sizes.len().saturating_sub(1));
        if page == self.page && self.scroll[1] > 0. {
            // The app was told of it, and says so again.
            return;
        }
        let gap = self.gap();
        let left = self.scroll[0];
        self.hold((page, [0.; 2]), [0., gap]);
        self.scroll[0] = left;
        self.scroll_by([0.; 2]);
        // The last pages may end up below the middle.
        self.page = page;
    }

    fn key(&mut self, key: Key) -> Result<(), PdfiumError> {
        let middle = self.view.map(|length| length / 2.);
        match key {
            Key::Lines(lines) => self.scroll_by(lines.map(|lines| lines * LINE * self.scale)),
            Key::Views(views) => {
                // Two lines stay, to read on from.
                let view = (self.view[1] - 2. * LINE * self.scale).max(LINE);
                self.scroll_by([0., views * view]);
            }
            Key::Start => self.scroll_by([0., f64::NEG_INFINITY]),
            Key::End => self.scroll_by([0., f64::INFINITY]),
            Key::Zoom(by) => self.zoom_to(self.zoom * by, middle),
            Key::Fit => self.zoom_to(1., middle),
            Key::SelectAll => {
                let last = self.sizes.len().saturating_sub(1);
                let end = with_text(self.parsed(last)?, |text| text.len())?;
                self.selection = Some([(0, 0), (last, (end.max(1) - 1) as usize)]);
            }
            // The viewer's: it has the clipboard.
            Key::Copy => {}
        }
        Ok(())
    }

    fn press(&mut self, at: [f64; 2], clicks: usize, extend: bool) -> Result<(), PdfiumError> {
        let end = self.character(at)?;
        let from = self.selection.map(|[from, _]| from).filter(|_| extend);
        self.pressed = Some((at, from.or(end)));
        self.selection = from.zip(end).map(|(from, end)| [from, end]);
        if clicks == 2
            && let Some((page, index)) = end
        {
            let word = with_text(self.parsed(page)?, |text| {
                let chars = text.chars();
                let in_word = |index: usize| {
                    chars
                        .get(index)
                        .ok()
                        .and_then(|char| char.unicode_char())
                        .is_some_and(char::is_alphanumeric)
                };
                let first = (0..index).rev().take_while(|index| in_word(*index)).last();
                let last = (index + 1..).take_while(|index| in_word(*index)).last();
                (first.unwrap_or(index), last.unwrap_or(index))
            })?;
            self.selection = Some([(page, word.0), (page, word.1)]);
        }
        Ok(())
    }

    fn drag(&mut self, at: [f64; 2]) -> Result<(), PdfiumError> {
        let Some((pressed, from)) = self.pressed else {
            return Ok(());
        };
        if !self.moved(pressed, at) {
            return Ok(());
        }
        // Over the margins it stays where it was.
        if let Some(to) = self.character(at)? {
            let from = from.unwrap_or(to);
            self.pressed = Some((pressed, Some(from)));
            self.selection = Some([from, to]);
        }
        Ok(())
    }

    fn moved(&self, from: [f64; 2], to: [f64; 2]) -> bool {
        (from[0] - to[0]).hypot(from[1] - to[1]) > SLOP * self.scale
    }

    /// A press that stayed where it was follows the link there; one out of the document is the app's to open.
    fn release(&mut self, at: [f64; 2]) -> Result<Option<String>, PdfiumError> {
        let Some((pressed, _)) = self.pressed.take() else {
            return Ok(None);
        };
        if self.moved(pressed, at) || self.selection.is_some() || self.sizes.is_empty() {
            return Ok(None);
        }
        let (page, points) = self.spot(at);
        let size = self.page_size(page);
        let page = self.parsed(page)?;
        let (x, y) = to_page(page, points, size)?;
        let Some(link) = page.links().link_at_point(x, y) else {
            return Ok(None);
        };
        let target = match link.action() {
            Some(PdfAction::Uri(action)) => return action.uri().map(Some),
            Some(PdfAction::LocalDestination(action)) => action.destination()?.page_index()?,
            _ => match link.destination() {
                Some(destination) => destination.page_index()?,
                None => return Ok(None),
            },
        };
        self.go_to(target);
        Ok(None)
    }

    /// The character nearest to a place in the view.
    fn character(&mut self, at: [f64; 2]) -> Result<Option<End>, PdfiumError> {
        if self.sizes.is_empty() {
            return Ok(None);
        }
        let (index, points) = self.spot(at);
        let size = self.page_size(index);
        let page = self.parsed(index)?;
        let (x, y) = to_page(page, points, size)?;
        let reach = PdfPoints::new(REACH);
        with_text(page, |text| {
            let chars = text.chars();
            let near = chars.get_char_near_point(x, reach, y, reach);
            near.map(|char| (index, char.index()))
        })
    }

    /// The selection's characters on a page.
    fn selected_on(&self, page: usize) -> Option<(usize, Option<usize>)> {
        let [from, to] = self.selection?;
        let (first, last) = (from.min(to), from.max(to));
        (first.0..=last.0).contains(&page).then(|| {
            (
                if page == first.0 { first.1 } else { 0 },
                (page == last.0).then_some(last.1),
            )
        })
    }

    fn selected(&mut self) -> Result<Option<String>, PdfiumError> {
        let mut selected = Vec::new();
        for page in 0..self.sizes.len() {
            let Some((first, last)) = self.selected_on(page) else {
                continue;
            };
            let text = with_text(&self.document.pages().get(page as i32)?, |text| {
                let chars = text.chars();
                let end = last.map_or(chars.len(), |last| (last + 1).min(chars.len()));
                (first..end)
                    .filter_map(|index| chars.get(index).ok()?.unicode_char())
                    .collect::<String>()
            })?;
            selected.push(text);
        }
        Ok((!selected.is_empty()).then(|| selected.join("\n")))
    }

    /// A page's size in device px, as it is drawn.
    fn page_size(&self, page: usize) -> [i32; 2] {
        self.sizes[page].map(|length| ((length * self.unit()).round() as i32).max(1))
    }

    fn parsed(&mut self, page: usize) -> Result<&PdfPage<'static>, PdfiumError> {
        let index = match self.pages.iter().position(|(index, _)| *index == page) {
            Some(index) => index,
            None => {
                let parsed = self.document.pages().get(page as i32)?;
                self.pages.push((page, parsed));
                self.pages.len() - 1
            }
        };
        Ok(&self.pages[index].1)
    }

    fn paint(&mut self, pixels: &mut Vec<u8>, size: [u32; 2]) -> Result<(), PdfiumError> {
        let [width, height] = size.map(|length| length as i32);
        pixels.clear();
        pixels.extend(
            BACKGROUND
                .iter()
                .cycle()
                .take(width as usize * height as usize * 4),
        );
        if self.sizes.is_empty() {
            return Ok(());
        }
        let top = self.scroll[1];
        let shown = self.page_at(top)..=self.page_at(top + self.view[1]);
        self.pages.retain(|(page, _)| shown.contains(page));
        for index in shown {
            let origin = self.origin(index);
            let [left, top] = [0, 1].map(|axis| (origin[axis] - self.scroll[axis]).round() as i32);
            let size = self.page_size(index);
            let selected = self.selected_on(index);
            let page = self.parsed(index)?;
            // Clears the page's own rectangle to white, then draws into it.
            let config = look(size)
                .set_origin(left, top)
                .set_reverse_byte_order(false);
            let mut bitmap = PdfBitmap::from_bytes(width, height, PdfBitmapFormat::BGRx, pixels)?;
            page.render_into_bitmap_with_config(&mut bitmap, &config)?;
            drop(bitmap);
            let Some((first, last)) = selected else {
                continue;
            };
            let lines = with_text(page, |text| {
                let end = last.map_or(text.len().max(0) as usize, |last| last + 1);
                text.segments_subset(first, end.saturating_sub(first))
                    .iter()
                    .map(|line| line.bounds())
                    .collect::<Vec<_>>()
            })?;
            for line in lines {
                let corners = [
                    page.points_to_pixels(line.left(), line.top(), &look(size))?,
                    page.points_to_pixels(line.right(), line.bottom(), &look(size))?,
                ];
                // A turned page swaps which corner is which.
                let [x, y] = [corners.map(|at| at.0 + left), corners.map(|at| at.1 + top)];
                tint(pixels, [width, height], span(x), span(y));
            }
        }
        Ok(())
    }
}

fn look([width, height]: [i32; 2]) -> PdfRenderConfig {
    PdfRenderConfig::new().set_fixed_size(width, height)
}

/// Points from a page's top left in the page's own space, whose origin and turn are its own.
fn to_page(
    page: &PdfPage,
    points: [f64; 2],
    size: [i32; 2],
) -> Result<(PdfPoints, PdfPoints), PdfiumError> {
    let shown = [page.width(), page.height()].map(|length| f64::from(length.value).max(1.));
    let [x, y] =
        [0, 1].map(|axis| (points[axis] / shown[axis] * f64::from(size[axis])).round() as i32);
    page.pixels_to_points(x, y, &look(size))
}

fn with_text<T>(page: &PdfPage, read: impl FnOnce(&PdfPageText) -> T) -> Result<T, PdfiumError> {
    page.text().map(|text| read(&text))
}

fn span([a, b]: [i32; 2]) -> [i32; 2] {
    [a.min(b), a.max(b)]
}

/// Multiplies a rectangle by the selection's colour, as a marker pen does.
fn tint(pixels: &mut [u8], [width, height]: [i32; 2], x: [i32; 2], y: [i32; 2]) {
    let [left, right] = x.map(|x| x.clamp(0, width) as usize);
    let [top, bottom] = y.map(|y| y.clamp(0, height) as usize);
    let rows = pixels.chunks_mut(width as usize * 4);
    for row in rows.take(bottom).skip(top) {
        for pixel in &mut row.as_chunks_mut::<4>().0[left..right] {
            for (channel, ink) in pixel.iter_mut().zip(SELECTION) {
                *channel = (u16::from(*channel) * ink / 255) as u8;
            }
        }
    }
}
