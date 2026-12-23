//! Style sheets: rules, `@keyframes` and `@media (prefers-reduced-motion)`, and which rules an element matches.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

use roxmltree::Node;

use super::{
    timing::Easing,
    value::{Variables, closing, split, substitute},
};

/// CSS for drawings: parse it once, and style any number of [`Drawing`](crate::Drawing)s with it.
///
/// Reads class, id, type, attribute, `:not()`, `:root`, `:first-child`, `:last-child`, `:nth-child()`,
/// `:nth-of-type()` and state (`:hover`) selectors with all four combinators, custom properties, `!important`,
/// `@keyframes`, and `@media (prefers-reduced-motion)`. Anything else is left out and listed by [`Self::skipped`].
#[derive(Clone, Debug, Default)]
pub struct Stylesheet {
    rules: Vec<Rule>,
    keyframes: HashMap<String, Vec<Keyframe>>,
    skipped: BTreeSet<String>,
}

/// Which motion setting a rule is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    Always,
    MotionReduced,
    MotionAllowed,
}

/// `@media` conditions a sheet knows, spaces removed. To support one, add a row.
const MEDIA: &[(&str, When)] = &[
    ("(prefers-reduced-motion:reduce)", When::MotionReduced),
    ("(prefers-reduced-motion)", When::MotionReduced),
    (
        "(prefers-reduced-motion:no-preference)",
        When::MotionAllowed,
    ),
    ("all", When::Always),
    ("screen", When::Always),
];

type Declarations = Vec<(String, String)>;

#[derive(Clone, Debug)]
struct Rule {
    selector: Selector,
    /// `!important`, then ids, then classes and their like, then types.
    weight: (bool, usize, usize, usize),
    when: When,
    set: Declarations,
}

/// One stop of a `@keyframes`, `at` 0 to 1.
#[derive(Clone, Debug)]
pub(crate) struct Keyframe {
    pub(crate) at: f64,
    pub(crate) easing: Option<Easing>,
    pub(crate) set: Declarations,
}

/// How a compound is tied to the one on its left.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Combinator {
    Descendant,
    Child,
    NextSibling,
    LaterSibling,
}

/// Compounds from the element outwards, each with its tie to the next one here.
type Selector = Vec<(Compound, Combinator)>;

/// `:nth-child(an+b)` and its like.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Nth {
    step: i32,
    offset: i32,
    of_type: bool,
    from_end: bool,
}

/// A selector without combinators (`g.leg:hover`). It also describes an element around a drawing, which has those
/// classes and states.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Compound {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    /// A name, and the value it must have.
    attributes: Vec<(String, Option<String>)>,
    /// Pseudo-classes only the app can know, such as `hover`.
    states: Vec<String>,
    root: bool,
    nth: Vec<Nth>,
    not: Vec<Compound>,
}

/// What a selector is matched against: an element of the drawing, or the innermost of the elements around it.
#[derive(Clone, Copy)]
pub(crate) enum Subject<'a> {
    Element(Node<'a, 'a>, &'a [Compound]),
    Around(&'a [Compound]),
}

impl<'a> Subject<'a> {
    fn parent(self) -> Option<Self> {
        match self {
            Self::Element(node, around) => match node.parent_element() {
                Some(parent) => Some(Self::Element(parent, around)),
                None => (!around.is_empty()).then_some(Self::Around(around)),
            },
            Self::Around(around) => match around.split_last() {
                Some((_, outer)) if !outer.is_empty() => Some(Self::Around(outer)),
                _ => None,
            },
        }
    }

    fn previous(self) -> Option<Self> {
        match self {
            Self::Element(node, around) => node
                .prev_sibling_element()
                .map(|node| Self::Element(node, around)),
            Self::Around(_) => None,
        }
    }

    fn matches(self, wanted: &Compound) -> bool {
        let own = match self {
            Self::Element(node, _) => wanted.matches_node(node),
            Self::Around(around) => around.last().is_some_and(|has| wanted.matches_around(has)),
        };
        own && (!wanted.root || self.parent().is_none())
            && !wanted.not.iter().any(|not| self.matches(not))
    }

    fn matches_selector(self, selector: &[(Compound, Combinator)]) -> bool {
        let Some(((compound, combinator), rest)) = selector.split_first() else {
            return true;
        };
        if !self.matches(compound) {
            return false;
        }
        if rest.is_empty() {
            return true;
        }
        let any = |step: fn(Self) -> Option<Self>| {
            std::iter::successors(step(self), |at| step(*at)).any(|at| at.matches_selector(rest))
        };
        match combinator {
            Combinator::Descendant => any(Self::parent),
            Combinator::LaterSibling => any(Self::previous),
            Combinator::Child => self.parent().is_some_and(|at| at.matches_selector(rest)),
            Combinator::NextSibling => self.previous().is_some_and(|at| at.matches_selector(rest)),
        }
    }
}

impl Nth {
    fn matches(self, node: Node) -> bool {
        let alike = |other: &Node| {
            other.is_element() && (!self.of_type || other.tag_name() == node.tag_name())
        };
        let before = match self.from_end {
            false => node.prev_siblings().skip(1).filter(alike).count(),
            true => node.next_siblings().skip(1).filter(alike).count(),
        };
        // The position from 1 is `step * n + offset` for some n from 0.
        let past = before as i64 + 1 - i64::from(self.offset);
        match i64::from(self.step) {
            0 => past == 0,
            step => past % step == 0 && past / step >= 0,
        }
    }
}

impl Compound {
    fn matches_node(&self, node: Node) -> bool {
        let is = |name: &str, value: &str| node.attribute(name) == Some(value);
        let classes = || node.attribute("class").unwrap_or("").split_whitespace();
        self.states.is_empty()
            && self
                .tag
                .as_deref()
                .is_none_or(|tag| node.tag_name().name() == tag)
            && self.id.as_deref().is_none_or(|id| is("id", id))
            && self
                .classes
                .iter()
                .all(|class| classes().any(|c| c == class))
            && self.attributes.iter().all(|(name, value)| match value {
                Some(value) => is(name, value),
                None => node.has_attribute(name.as_str()),
            })
            && self.nth.iter().all(|nth| nth.matches(node))
    }

    fn matches_around(&self, has: &Compound) -> bool {
        self.nth.is_empty()
            && (self.tag.is_none() || self.tag == has.tag)
            && (self.id.is_none() || self.id == has.id)
            && self.classes.iter().all(|class| has.classes.contains(class))
            && self.states.iter().all(|state| has.states.contains(state))
            && self.attributes.iter().all(|(name, value)| {
                has.attributes
                    .iter()
                    .any(|(n, v)| n == name && (value.is_none() || v == value))
            })
    }

    /// Reads `g.leg:nth-child(2)`; `None` for anything this crate does not match.
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let mut out = Self::default();
        let name_end = |s: &str| s.find(['.', '#', ':', '[', '(']).unwrap_or(s.len());
        let (tag, mut rest) = s.split_at(name_end(s));
        out.tag = (!tag.is_empty() && tag != "*").then(|| tag.into());
        while let Some(kind) = rest.chars().next() {
            rest = &rest[kind.len_utf8()..];
            if kind == '[' {
                let (inside, after) = rest.split_once(']')?;
                rest = after;
                out.attributes.push(match inside.split_once('=') {
                    // `~=`, `^=` and the like.
                    Some((name, _)) if name.ends_with(['~', '|', '^', '$', '*']) => return None,
                    Some((name, value)) => {
                        let value = value.trim().trim_matches(['"', '\'']);
                        (name.trim().into(), Some(value.into()))
                    }
                    None => (inside.trim().into(), None),
                });
                continue;
            }
            let (name, after) = rest.split_at(name_end(rest));
            rest = after;
            if name.is_empty() {
                return None;
            }
            match kind {
                '.' => out.classes.push(name.into()),
                '#' => out.id = Some(name.into()),
                ':' => {
                    let mut argument = None;
                    if rest.starts_with('(') {
                        let end = closing(rest, 0)?;
                        argument = Some(rest[1..end].trim());
                        rest = &rest[end + 1..];
                    }
                    out.pseudo_class(name, argument)?;
                }
                _ => return None,
            }
        }
        Some(out)
    }

    fn pseudo_class(&mut self, name: &str, argument: Option<&str>) -> Option<()> {
        /// `:nth-*` by name: counts its own type only, counts from the end. `first-` and `last-` are the first of them.
        const NTH: &[(&str, bool, bool)] = &[
            ("nth-child", false, false),
            ("nth-of-type", true, false),
            ("nth-last-child", false, true),
            ("nth-last-of-type", true, true),
            ("first-child", false, false),
            ("first-of-type", true, false),
            ("last-child", false, true),
            ("last-of-type", true, true),
        ];
        /// States an app may give the elements around a drawing. To support one, add it.
        const STATES: &[&str] = &[
            "hover",
            "active",
            "focus",
            "focus-visible",
            "focus-within",
            "checked",
            "disabled",
        ];
        if let Some(&(_, of_type, from_end)) = NTH.iter().find(|(n, ..)| *n == name) {
            let (step, offset) = match argument {
                Some(formula) => nth_formula(formula)?,
                None if name.starts_with("nth") => return None,
                None => (0, 1),
            };
            self.nth.push(Nth {
                step,
                offset,
                of_type,
                from_end,
            });
            return Some(());
        }
        match (name, argument) {
            ("root", None) => self.root = true,
            ("not", Some(list)) => {
                for one in split(list, |c| c == ',') {
                    self.not.push(Self::parse(one)?);
                }
            }
            (state, None) if STATES.contains(&state) => self.states.push(state.into()),
            _ => return None,
        }
        Some(())
    }

    /// Ids, classes and types, as CSS weighs them.
    fn weight(&self) -> (usize, usize, usize) {
        let own = (
            usize::from(self.id.is_some()),
            self.classes.len()
                + self.attributes.len()
                + self.states.len()
                + self.nth.len()
                + usize::from(self.root),
            usize::from(self.tag.is_some()),
        );
        self.not.iter().map(Self::weight).fold(own, add)
    }
}

fn add(a: (usize, usize, usize), b: (usize, usize, usize)) -> (usize, usize, usize) {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

/// `2n + 1`, `odd`, `-n+3`, `4` as (step, offset).
fn nth_formula(s: &str) -> Option<(i32, i32)> {
    let s: String = s.split_whitespace().collect();
    match s.as_str() {
        "odd" => Some((2, 1)),
        "even" => Some((2, 0)),
        s => match s.split_once('n') {
            None => Some((0, s.parse().ok()?)),
            Some((step, offset)) => Some((
                match step {
                    "" | "+" => 1,
                    "-" => -1,
                    step => step.parse().ok()?,
                },
                match offset {
                    "" => 0,
                    offset => offset.parse().ok()?,
                },
            )),
        },
    }
}

fn selector(s: &str) -> Option<Selector> {
    let mut out: Selector = Vec::new();
    let mut combinator = Combinator::Descendant;
    // Combinators need no spaces around them; `+` inside `:nth-child(2n+1)` is not one.
    let mut spaced = String::with_capacity(s.len());
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        match c {
            '>' | '+' | '~' if depth == 0 => spaced.extend([' ', c, ' ']),
            c => spaced.push(c),
        }
    }
    for word in split(&spaced, char::is_whitespace) {
        combinator = match word {
            ">" => Combinator::Child,
            "+" => Combinator::NextSibling,
            "~" => Combinator::LaterSibling,
            word => {
                // The tie belongs to this compound: it says where to look for the one before it.
                out.insert(0, (Compound::parse(word)?, combinator));
                Combinator::Descendant
            }
        };
    }
    (!out.is_empty() && combinator == Combinator::Descendant).then_some(out)
}

/// `name: value` pairs; custom properties keep their case.
pub(crate) fn declarations(body: &str) -> Declarations {
    split(body, |c| c == ';')
        .into_iter()
        .filter_map(|one| one.split_once(':'))
        .map(|(name, value)| {
            let name = name.trim();
            let name = match name.starts_with("--") {
                true => name.into(),
                false => name.to_ascii_lowercase(),
            };
            (name, value.trim().into())
        })
        .collect()
}

fn keyframes(body: &str) -> Vec<Keyframe> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('{') {
        let end = closing(rest, open).unwrap_or(rest.len());
        let mut set = declarations(&rest[open + 1..end]);
        let easing = set
            .iter()
            .position(|(name, _)| name == "animation-timing-function")
            .and_then(|i| Easing::parse(&set.remove(i).1));
        for stop in rest[..open].split(',').map(str::trim) {
            let at = match stop {
                "from" => Some(0.),
                "to" => Some(1.),
                stop => stop
                    .strip_suffix('%')
                    .and_then(|percent| percent.parse::<f64>().ok())
                    .map(|percent| percent / 100.),
            };
            out.extend(at.map(|at| Keyframe {
                at,
                easing,
                set: set.clone(),
            }));
        }
        rest = rest.get(end + 1..).unwrap_or("");
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

fn without_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, comment)) = rest.split_once("/*") {
        out.push_str(before);
        rest = comment.split_once("*/").map_or("", |(_, after)| after);
    }
    out + rest
}

impl Stylesheet {
    /// Reads `css`. As in a browser nothing in it is an error: what it can't use is in [`Self::skipped`].
    pub fn parse(css: &str) -> Self {
        let mut out = Self::default();
        out.push(css);
        out
    }

    /// Adds more CSS after what is there.
    pub fn push(&mut self, css: &str) {
        self.read(&without_comments(css), When::Always);
    }

    /// The selectors and at-rules this crate does not read, sorted.
    pub fn skipped(&self) -> impl Iterator<Item = &str> {
        self.skipped.iter().map(String::as_str)
    }

    fn read(&mut self, css: &str, when: When) {
        let mut rest = css;
        while let Some(stop) = rest.find(['{', ';']) {
            let head = rest[..stop].trim();
            if rest[stop..].starts_with(';') {
                // `@import …;`
                if !head.is_empty() {
                    self.skipped.insert(head.into());
                }
                rest = &rest[stop + 1..];
                continue;
            }
            let end = closing(rest, stop).unwrap_or(rest.len());
            let body = &rest[stop + 1..end];
            rest = rest.get(end + 1..).unwrap_or("");
            let mut words = head.splitn(2, char::is_whitespace);
            match (words.next(), words.next()) {
                (Some("@keyframes" | "@-webkit-keyframes"), Some(name)) => {
                    let name = name.trim().trim_matches(['"', '\'']);
                    self.keyframes.insert(name.into(), keyframes(body));
                }
                (Some("@media"), Some(condition)) => {
                    let bare: String = condition.split_whitespace().collect();
                    match MEDIA.iter().find(|(name, _)| *name == bare) {
                        Some((_, When::Always)) => self.read(body, when),
                        Some((_, inner)) if when == When::Always || when == *inner => {
                            self.read(body, *inner);
                        }
                        // One inside the other: never true.
                        Some(_) => {}
                        None => {
                            self.skipped.insert(head.into());
                        }
                    }
                }
                (Some(at), _) if at.starts_with('@') => {
                    self.skipped.insert(head.into());
                }
                _ => self.rule(head, body, when),
            }
        }
    }

    fn rule(&mut self, head: &str, body: &str, when: When) {
        let (mut important, mut normal) = (Vec::new(), Vec::new());
        for (name, value) in declarations(body) {
            match value.strip_suffix("!important") {
                Some(value) => important.push((name, value.trim_end().to_owned())),
                None => normal.push((name, value)),
            }
        }
        for one in split(head, |c| c == ',') {
            let Some(selector) = selector(one) else {
                self.skipped.insert(one.into());
                continue;
            };
            let (ids, classes, types) = selector
                .iter()
                .map(|(compound, _)| compound.weight())
                .fold((0, 0, 0), add);
            for (is_important, set) in [(false, &normal), (true, &important)] {
                if !set.is_empty() {
                    self.rules.push(Rule {
                        selector: selector.clone(),
                        weight: (is_important, ids, classes, types),
                        when,
                        set: set.clone(),
                    });
                }
            }
        }
    }

    /// Whether the sheet says itself what reduced motion looks like.
    pub(crate) fn handles_reduced_motion(&self) -> bool {
        self.rules.iter().any(|rule| rule.when != When::Always)
    }

    pub(crate) fn keyframes(&self, name: &str) -> Option<&[Keyframe]> {
        self.keyframes.get(name).map(Vec::as_slice)
    }

    /// Everything the rules, and the element's own `style`, declare for it, over `declared` (its attributes).
    pub(crate) fn cascade(
        &self,
        subject: Subject,
        reduce_motion: bool,
        mut declared: HashMap<String, String>,
    ) -> HashMap<String, String> {
        let unwanted = match reduce_motion {
            true => When::MotionAllowed,
            false => When::MotionReduced,
        };
        let mut hits: Vec<&Rule> = self
            .rules
            .iter()
            .filter(|rule| rule.when != unwanted && subject.matches_selector(&rule.selector))
            .collect();
        // Stable: of two that weigh the same, the later wins.
        hits.sort_by_key(|rule| rule.weight);
        let important = hits.partition_point(|rule| !rule.weight.0);
        let style = match subject {
            Subject::Element(node, _) => declarations(node.attribute("style").unwrap_or("")),
            Subject::Around(_) => Vec::new(),
        };
        let rules = |hits: &[&Rule]| hits.iter().flat_map(|rule| rule.set.clone()).collect();
        let sets: [Declarations; 3] = [rules(&hits[..important]), style, rules(&hits[important..])];
        for (name, value) in sets.into_iter().flatten() {
            // A shorthand sets its longhands too.
            if name == "animation" || name == "font" {
                declared.retain(|k, _| !(k.starts_with(&name) && k[name.len()..].starts_with('-')));
            }
            declared.insert(name, value);
        }
        declared
    }
}

/// Whether `value` uses the custom property `name`.
fn uses(value: &str, name: &str) -> bool {
    value.match_indices(name).any(|(at, _)| {
        let after = value[at + name.len()..].chars().next();
        value[..at].trim_end().ends_with("var(")
            && !after.is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    })
}

/// Splits custom properties off `declared` into `variables`, then fills them into the rest; a declaration whose
/// variable is missing is dropped, and so are properties that need each other in a circle.
pub(crate) fn resolve(
    declared: HashMap<String, String>,
    variables: &mut Arc<Variables>,
) -> HashMap<String, String> {
    let (mut custom, rest): (HashMap<_, _>, HashMap<_, _>) = declared
        .into_iter()
        .partition(|(name, _)| name.starts_with("--"));
    if !custom.is_empty() {
        let known = Arc::make_mut(variables);
        custom.keys().for_each(|name| {
            known.remove(name);
        });
        // Those that need no other one first, then those that need them.
        while let Some(ready) = custom
            .iter()
            .find(|(_, value)| !custom.keys().any(|name| uses(value, name)))
            .map(|(name, _)| name.clone())
        {
            let value = custom.remove(&ready).and_then(|v| substitute(&v, known));
            if let Some(value) = value {
                known.insert(ready, value);
            }
        }
    }
    rest.into_iter()
        .filter_map(|(name, value)| Some((name, substitute(&value, variables)?)))
        .collect()
}
