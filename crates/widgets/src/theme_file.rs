//! A theme's tokens as text (docs/theme-file.md): `theme.toml` names tokens by their place in [`Theme`] and gives them
//! values. An app that ships one reads it with `include_str!`; under `cargo parallax dev` a saved change shows in the
//! running app without a compile.

use std::time::Duration;

use gpui::{Hsla, Pixels, px};

use crate::color_picker::{from_hex, to_hex};
use crate::{Appearance, Error, Theme};

/// A token's place in the theme, by what it holds.
#[derive(Clone, Copy)]
enum Place {
    Color(fn(&mut Theme) -> &mut Hsla),
    Length(fn(&mut Theme) -> &mut Pixels),
    Number(fn(&mut Theme) -> &mut f32),
    Time(fn(&mut Theme) -> &mut Duration),
}

/// What a token holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TokenValue {
    /// A colour: `"#2563eb"`, or `"#2563eb80"` when translucent.
    Color(Hsla),
    /// A length in logical pixels: `8`.
    Length(Pixels),
    /// A plain number: `1.4`.
    Number(f32),
    /// A time in milliseconds: `500`.
    Time(Duration),
}

impl TokenValue {
    /// The value as a theme file writes it.
    pub fn text(self) -> String {
        let number = |v: f32| format!("{}", (v * 1000.).round() / 1000.);
        match self {
            Self::Color(color) => format!("\"{}\"", to_hex(color).to_lowercase()),
            Self::Length(length) => number(f32::from(length)),
            Self::Number(v) => number(v),
            Self::Time(time) => time.as_millis().to_string(),
        }
    }
}

/// One of the theme's tokens a theme file can name.
pub struct ThemeToken {
    /// Its place in `Theme`, as code: `size.controls[1].height`.
    code: &'static str,
    place: Place,
}

/// A control size's place in `SizeTokens::controls`, and what a theme file calls it.
const CONTROL_SIZES: [(&str, &str); 3] = [("[0]", ".small"), ("[1]", ".medium"), ("[2]", ".large")];

impl ThemeToken {
    /// Its name in a theme file: `size.controls.medium.height`.
    pub fn name(&self) -> String {
        CONTROL_SIZES
            .iter()
            .fold(self.code.replace(' ', ""), |name, (index, size)| {
                name.replace(index, size)
            })
    }

    /// Its place as code: `theme.size.controls[1].height`.
    pub fn code(&self) -> String {
        format!("theme.{}", self.code.replace(' ', ""))
    }

    /// What it holds in `theme`.
    pub fn read(&self, theme: &mut Theme) -> TokenValue {
        match self.place {
            Place::Color(at) => TokenValue::Color(*at(theme)),
            Place::Length(at) => TokenValue::Length(*at(theme)),
            Place::Number(at) => TokenValue::Number(*at(theme)),
            Place::Time(at) => TokenValue::Time(*at(theme)),
        }
    }

    /// Puts `value` there; one of another kind changes nothing.
    pub fn write(&self, theme: &mut Theme, value: TokenValue) {
        match (self.place, value) {
            (Place::Color(at), TokenValue::Color(value)) => *at(theme) = value,
            (Place::Length(at), TokenValue::Length(value)) => *at(theme) = value,
            (Place::Number(at), TokenValue::Number(value)) => *at(theme) = value,
            (Place::Time(at), TokenValue::Time(value)) => *at(theme) = value,
            (Place::Color(_) | Place::Length(_) | Place::Number(_) | Place::Time(_), _) => {}
        }
    }

    /// `value` as this token takes it, or what it takes instead.
    fn parse(&self, value: &toml::Value) -> Result<TokenValue, &'static str> {
        let number = value
            .as_float()
            .or(value.as_integer().map(|whole| whole as f64))
            .filter(|v| v.is_finite() && *v >= 0.)
            .map(|v| v as f32);
        match self.place {
            Place::Color(_) => value
                .as_str()
                .and_then(from_hex)
                .map(TokenValue::Color)
                .ok_or("a colour, \"#rrggbb\" or \"#rrggbbaa\""),
            Place::Length(_) => number
                .map(|v| TokenValue::Length(px(v)))
                .ok_or("a length in pixels, 0 or more"),
            Place::Number(_) => number.map(TokenValue::Number).ok_or("a number, 0 or more"),
            Place::Time(_) => number
                .and_then(|v| Duration::try_from_secs_f32(v / 1000.).ok())
                .map(TokenValue::Time)
                .ok_or("a time in milliseconds, 0 or more"),
        }
    }
}

/// A token at its place in `Theme`: `token!(Color, colors.primary)`.
macro_rules! token {
    ($kind:ident, $($place:tt)+) => {
        ThemeToken {
            code: stringify!($($place)+),
            place: Place::$kind(|theme| &mut theme.$($place)+),
        }
    };
}

/// Every token a theme file and the dev overlay can set, in the order the overlay lists them. To open another field of
/// `Theme` to them: a row.
pub const THEME_TOKENS: &[ThemeToken] = &[
    token!(Color, colors.background),
    token!(Color, colors.foreground),
    token!(Color, colors.surface),
    token!(Color, colors.surface_foreground),
    token!(Color, colors.primary),
    token!(Color, colors.primary_foreground),
    token!(Color, colors.primary_hover),
    token!(Color, colors.primary_active),
    token!(Color, colors.secondary),
    token!(Color, colors.secondary_foreground),
    token!(Color, colors.secondary_hover),
    token!(Color, colors.secondary_active),
    token!(Color, colors.muted),
    token!(Color, colors.muted_foreground),
    token!(Color, colors.disabled_foreground),
    token!(Color, colors.accent),
    token!(Color, colors.accent_foreground),
    token!(Color, colors.danger),
    token!(Color, colors.danger_foreground),
    token!(Color, colors.danger_hover),
    token!(Color, colors.danger_active),
    token!(Color, colors.border),
    token!(Color, colors.input),
    token!(Color, colors.slider_track),
    token!(Color, colors.thumb),
    token!(Color, colors.ring),
    token!(Color, colors.overlay),
    token!(Color, colors.selection),
    token!(Color, colors.shadow),
    token!(Length, radius.sm),
    token!(Length, radius.md),
    token!(Length, radius.lg),
    token!(Length, radius.dialog),
    token!(Length, radius.card),
    token!(Length, radius.full),
    token!(Length, space.inline),
    token!(Length, space.tight),
    token!(Length, space.related),
    token!(Length, space.group),
    token!(Length, space.section),
    token!(Length, space.page),
    token!(Length, size.controls[0].height),
    token!(Length, size.controls[0].padding_x),
    token!(Length, size.controls[0].gap),
    token!(Length, size.controls[0].icon_size),
    token!(Length, size.controls[1].height),
    token!(Length, size.controls[1].padding_x),
    token!(Length, size.controls[1].gap),
    token!(Length, size.controls[1].icon_size),
    token!(Length, size.controls[2].height),
    token!(Length, size.controls[2].padding_x),
    token!(Length, size.controls[2].gap),
    token!(Length, size.controls[2].icon_size),
    token!(Length, size.min_touch_target),
    token!(Length, size.border_width),
    token!(Length, size.focus_ring_width),
    token!(Length, size.overlay_offset),
    token!(Length, size.overlay_margin),
    token!(Length, size.overlay_padding),
    token!(Length, size.popover_padding),
    token!(Length, size.dialog_padding),
    token!(Length, size.toast_padding),
    token!(Length, size.list_max_height),
    token!(Length, size.menu_max_width),
    token!(Length, size.menu_max_height),
    token!(Length, size.tooltip_max_width),
    token!(Length, size.dialogs.width),
    token!(Length, size.nav.app_bar_height),
    token!(Length, size.nav.tab_bar_height),
    token!(Length, size.nav.rail_width),
    token!(Length, size.nav.icon_size),
    token!(Length, text.display.size),
    token!(Number, text.display.line_height),
    token!(Length, text.title.size),
    token!(Number, text.title.line_height),
    token!(Length, text.body.size),
    token!(Number, text.body.line_height),
    token!(Length, text.body_small.size),
    token!(Number, text.body_small.line_height),
    token!(Length, text.label_large.size),
    token!(Number, text.label_large.line_height),
    token!(Length, text.label.size),
    token!(Number, text.label.line_height),
    token!(Length, text.label_small.size),
    token!(Number, text.label_small.line_height),
    token!(Length, text.caption.size),
    token!(Number, text.caption.line_height),
    token!(Length, text.caption_small.size),
    token!(Number, text.caption_small.line_height),
    token!(Length, text.h1.size),
    token!(Number, text.h1.line_height),
    token!(Length, text.h2.size),
    token!(Number, text.h2.line_height),
    token!(Length, text.h3.size),
    token!(Number, text.h3.line_height),
    token!(Length, text.mono.size),
    token!(Number, text.mono.line_height),
    token!(Number, text.measure),
    token!(Number, text.paragraph_gap),
    token!(Time, motion.tooltip_show_delay),
    token!(Time, motion.tooltip_grace_period),
    token!(Time, motion.tooltip_touch_duration),
    token!(Time, motion.touch_press_memory),
];

/// A theme file, read: tokens and their values.
///
/// ```toml
/// [colors]
/// primary = "#2563eb"
///
/// [radius]
/// md = 10
///
/// [dark.colors]
/// primary = "#60a5fa"
/// ```
///
/// Under `[light…]` and `[dark…]` a token holds in that appearance alone, over the common one.
#[derive(Clone, Default)]
pub struct ThemeFile {
    common: Vec<(&'static ThemeToken, TokenValue)>,
    light: Vec<(&'static ThemeToken, TokenValue)>,
    dark: Vec<(&'static ThemeToken, TokenValue)>,
}

impl ThemeFile {
    /// Reads `text`. [`Error::ThemeFile`] says which token is unknown or what its value should be.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut table: toml::Table =
            toml::from_str(text).map_err(|error| Error::ThemeFile(error.to_string()))?;
        let mut of = |appearance| match table.remove(appearance) {
            None => Ok(Vec::new()),
            Some(toml::Value::Table(table)) => tokens_in(table),
            Some(_) => Err(Error::ThemeFile(format!(
                "`{appearance}` is a table: [{appearance}.colors]"
            ))),
        };
        Ok(Self {
            light: of("light")?,
            dark: of("dark")?,
            common: tokens_in(table)?,
        })
    }
}

/// The tokens `table` names, however deep.
fn tokens_in(table: toml::Table) -> Result<Vec<(&'static ThemeToken, TokenValue)>, Error> {
    let mut found = Vec::new();
    let mut open: Vec<(String, toml::Value)> = table.into_iter().collect();
    while let Some((name, value)) = open.pop() {
        if let toml::Value::Table(inner) = value {
            open.extend(
                inner
                    .into_iter()
                    .map(|(key, value)| (format!("{name}.{key}"), value)),
            );
            continue;
        }
        let token = THEME_TOKENS
            .iter()
            .find(|token| token.name() == name)
            .ok_or_else(|| Error::ThemeFile(format!("no token is called `{name}`")))?;
        let value = token
            .parse(&value)
            .map_err(|takes| Error::ThemeFile(format!("`{name}` takes {takes}, not `{value}`")))?;
        found.push((token, value));
    }
    Ok(found)
}

impl Theme {
    /// Puts `file`'s tokens over this theme's. Each changes its own field and nothing derived from it: a control
    /// painted with `colors.primary` follows, the `colors.primary_hover` beside it is a token of its own.
    ///
    /// ```ignore
    /// let file = ThemeFile::parse(include_str!("../theme.toml"))?;
    /// let mut theme = Theme::neutral(appearance, &behaviour);
    /// theme.apply_file(&file);
    /// theme.set(cx);
    /// ```
    pub fn apply_file(&mut self, file: &ThemeFile) {
        let own = match self.appearance {
            Appearance::Light => &file.light,
            Appearance::Dark => &file.dark,
        };
        for (token, value) in file.common.iter().chain(own) {
            token.write(self, *value);
        }
    }
}
