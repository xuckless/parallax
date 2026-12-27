//! The app's translations as `cargo parallax dev` changes them in the running app (docs/i18n.md).

use std::borrow::Cow;

use rust_i18n::Backend;

/// What to give `rust_i18n::i18n!` for its translations to change as their files are saved under `cargo parallax dev`:
/// `i18n!("locales", backend = parallax::widgets::i18n::ReloadedStrings)`. It holds the files saved since the app
/// started; a key they lack is found among those built in. In a release build it holds nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReloadedStrings;

#[cfg(debug_assertions)]
mod saved {
    use std::collections::BTreeMap;
    use std::sync::{PoisonError, RwLock};

    /// Language → key → text.
    pub(super) type Strings = BTreeMap<String, BTreeMap<String, String>>;

    /// A static, not the app's state, because `rust-i18n` forces it: `t!` has no `App` to look in, and calls its
    /// backend from any thread.
    static SAVED: RwLock<Strings> = RwLock::new(BTreeMap::new());

    pub(super) fn read<R>(look: impl FnOnce(&Strings) -> R) -> R {
        look(&SAVED.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub(super) fn replace(strings: Strings) {
        *SAVED.write().unwrap_or_else(PoisonError::into_inner) = strings;
    }
}

/// Shows `strings` (language → key → text) in place of the app's and redraws every window.
#[cfg(debug_assertions)]
pub(crate) fn set(
    strings: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    cx: &mut gpui::App,
) {
    saved::replace(strings);
    cx.refresh_windows();
}

impl Backend for ReloadedStrings {
    fn available_locales(&self) -> Vec<Cow<'_, str>> {
        cfg_select! {
            debug_assertions => saved::read(|strings| strings.keys().cloned().map(Cow::Owned).collect()),
            _ => Vec::new(),
        }
    }

    fn translate(&self, locale: &str, key: &str) -> Option<Cow<'_, str>> {
        cfg_select! {
            debug_assertions => saved::read(|strings| strings.get(locale)?.get(key).cloned().map(Cow::Owned)),
            _ => {{
                let _ = (locale, key);
                None
            }}
        }
    }

    fn messages_for_locale(&self, locale: &str) -> Option<Vec<(Cow<'_, str>, Cow<'_, str>)>> {
        cfg_select! {
            debug_assertions => saved::read(|strings| {
                let strings = strings.get(locale)?.iter();
                Some(
                    strings
                        .map(|(key, text)| (Cow::Owned(key.clone()), Cow::Owned(text.clone())))
                        .collect(),
                )
            }),
            _ => {{
                let _ = locale;
                None
            }}
        }
    }
}
