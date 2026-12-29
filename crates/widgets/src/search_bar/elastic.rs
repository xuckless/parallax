// Written for Parallax on the elastic field ([`crate::text_field::elastic`]); the owner's design has no search field,
// so its input (overlays.tsx `Input`, overlays.css `.ur-o-field`) is the source: one filled, borderless 44 px field.

//! The elastic search bar: the elastic field with a magnifier that morphs into a clear × as text arrives (one
//! skeleton of three strokes, moved by one spring), the placeholder in the value's place, no label.

use gpui::{App, Entity, IntoElement, RenderOnce, Window};

use crate::slider::elastic::Rule;
use crate::text_field::elastic::{
    Config, ElasticField, ElasticFieldState, FieldMetrics, FieldTuning, Lead, Trail,
};

/// The search bar's composition: a leading magnifier, no label, no helper line.
pub const CONFIG: Config = Config {
    lead: Lead::Search,
    trail: Trail::None,
    labelled: false,
    helper: false,
};

/// The search bar's geometry table: the field's with its leading icon rows.
pub fn geometry(m: &FieldMetrics, t: &FieldTuning) -> Vec<Rule> {
    crate::text_field::elastic::geometry(m, t, CONFIG)
}

/// The elastic search bar over a field state. Tapping the icon clears the text once there is some.
#[derive(IntoElement)]
pub struct ElasticSearchBar {
    field: ElasticField,
}

impl ElasticSearchBar {
    /// A search bar over `state`, 300 px wide.
    pub fn new(state: &Entity<ElasticFieldState>) -> Self {
        Self {
            field: ElasticField::new(state).lead(Lead::Search),
        }
    }

    /// The bar's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.field = self.field.width(width);
        self
    }

    /// The field, for its builders (metrics, tuning, parts hook).
    pub fn field(self, f: impl FnOnce(ElasticField) -> ElasticField) -> Self {
        Self {
            field: f(self.field),
        }
    }
}

impl RenderOnce for ElasticSearchBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.field
    }
}
