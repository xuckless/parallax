//! The generic container widgets: card, avatar, list, expander, scroll view and scrollbar, virtual list, carousel,
//! pull-to-refresh and swipe actions. Each is a new implementation next to the OS-look one (additive), built on the
//! shared [`kit`]: every number a derived field, a deterministic clock, parts on whole device pixels.

pub mod kit;

pub mod avatar;
pub mod card;
pub mod list;

/// The containers' sizes and feel in the theme (`theme.parts.containers`): a brand sets them app-wide; an instance's
/// `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ContainersTokens {
    /// The avatar.
    pub avatar: avatar::AvatarTokens,
    /// The card.
    pub card: card::CardTokens,
    /// The list.
    pub list: list::ListTokens,
}
