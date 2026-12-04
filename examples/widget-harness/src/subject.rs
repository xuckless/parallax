//! The widget on the instrumented page: one model type over the elastic slider's and the elastic switch's, so
//! recording, replay, the timeline and the report work the same for both. Add a variant per instrumented widget.

use parallax::widgets::slider::elastic::{ElasticModel, Hold, Input, Rule, Timed};
use parallax::widgets::switch::elastic::{self as switch, SwitchInput, SwitchModel};

/// A widget's motion model.
#[derive(Clone, Debug, PartialEq)]
pub enum Model {
    Slider(ElasticModel),
    Switch(SwitchModel),
}

/// One input to either model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Slider(Input),
    Switch(SwitchInput),
}

impl Model {
    pub fn time(&self) -> f64 {
        match self {
            Model::Slider(m) => m.time,
            Model::Switch(m) => m.time,
        }
    }

    pub fn set_time(&mut self, t: f64) {
        match self {
            Model::Slider(m) => m.time = t,
            Model::Switch(m) => m.time = t,
        }
    }

    pub fn advance_to(&mut self, t: f64) {
        match self {
            Model::Slider(m) => m.advance_to(t),
            Model::Switch(m) => m.advance_to(t),
        }
    }

    /// Applies `timed` if it is this widget's input (another widget's is ignored).
    pub fn apply(&mut self, timed: Timed<Act>) {
        match (self, timed.input) {
            (Model::Slider(m), Act::Slider(input)) => m.apply(Timed { t: timed.t, input }),
            (Model::Switch(m), Act::Switch(input)) => m.apply(Timed { t: timed.t, input }),
            (Model::Slider(_), Act::Switch(_)) | (Model::Switch(_), Act::Slider(_)) => {}
        }
    }

    pub fn moving(&self) -> bool {
        match self {
            Model::Slider(m) => m.moving(),
            Model::Switch(m) => m.moving(),
        }
    }

    /// The same model let go: no pointer holds it (the live model kept while a recording replays).
    pub fn released(mut self) -> Self {
        match &mut self {
            Model::Slider(m) => {
                m.hold = Hold::Free {
                    target: m.fraction(),
                };
            }
            Model::Switch(m) => {
                m.hold = switch::Hold::Free { on: m.on() };
            }
        }
        self
    }

    /// Whether `rule` holds now.
    pub fn applies(&self, rule: &Rule) -> bool {
        match self {
            Model::Slider(m) => parallax::widgets::slider::elastic::applies(rule, m),
            Model::Switch(m) => switch::applies(rule, m),
        }
    }
}
