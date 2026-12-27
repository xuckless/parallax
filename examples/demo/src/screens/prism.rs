//! Prism, the assistant. The first page shows the Parallax mark and suggestion chips; asking adds the question as a
//! bubble, Prism thinks (a spinner) and then the answer streams in word by word like a typewriter: paragraphs as
//! Prose, headings, bullets, Rust snippets in mono, then the sources chip and the actions row. The input bar at the
//! bottom is one row, like X's: attach, the field, a mode Select, and a mic that becomes send once there is a draft.
//!
//! Answers are canned (data.rs, `PRISM_ANSWERS`): the first whose keyword is in the question, else the fallback. No
//! model, no network.

use std::time::Duration;

use parallax::gpui::{
    AnyElement, ClipboardItem, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Task, Window, div, px,
};
use parallax::icons::icon;
use parallax::widgets::button::elastic::{Icon, Variant};
use parallax::widgets::generic::{Button, Select, TextField};
use parallax::widgets::{
    ActiveTheme as _, Avatar, AvatarGroup, AvatarSize, Cluster, Prose, ScrollView, Space, Spinner,
    Text,
};

use crate::data::{Answer, Block, PRISM_ANSWERS, PRISM_SUGGESTIONS};
use crate::state::{self, Paraphrase};
use crate::theme::Palette;

/// The modes the Select offers. To add one: a row.
const MODES: [&str; 3] = ["Auto", "Fast", "Expert"];
/// How long Prism "thinks" before the first word.
const THINK: Duration = Duration::from_millis(1100);
/// One typewriter step, and the units (words; lines in code) it adds.
const STEP: Duration = Duration::from_millis(45);
const PER_STEP: usize = 2;

/// Where an answer is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reply {
    Thinking,
    /// `units` shown so far.
    Streaming {
        units: usize,
    },
    Done,
}

/// The person's verdict on an answer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Vote {
    None,
    Up,
    Down,
}

/// What an answer's action buttons do.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Copy,
    Regenerate,
    Vote(Vote),
    Share,
}

/// The actions under an answer: (action, icon, label). To add one: a variant and a row.
const ACTIONS: [(Action, &str, &str); 5] = [
    (Action::Copy, "copy", "Copy"),
    (Action::Regenerate, "refresh-cw", "Regenerate"),
    (Action::Vote(Vote::Up), "thumbs-up", "Good answer"),
    (Action::Vote(Vote::Down), "thumbs-down", "Bad answer"),
    (Action::Share, "share", "Share"),
];

struct Turn {
    question: SharedString,
    answer: &'static Answer,
    reply: Reply,
    vote: Vote,
}

pub struct Prism {
    pub app: Entity<Paraphrase>,
    draft: SharedString,
    mode: usize,
    turns: Vec<Turn>,
    scroll: ScrollHandle,
    /// The answer streaming now; a new question drops (cancels) it.
    _stream: Option<Task<()>>,
}

impl Prism {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        Prism {
            app,
            draft: SharedString::default(),
            mode: 0,
            turns: Vec::new(),
            scroll: ScrollHandle::new(),
            _stream: None,
        }
    }

    /// Prism with suggestion `n` already asked and answered (the `ask:<n>` route).
    pub fn asked(app: Entity<Paraphrase>, n: usize, cx: &mut Context<Self>) -> Self {
        let mut prism = Self::new(app, cx);
        let question = PRISM_SUGGESTIONS[n % PRISM_SUGGESTIONS.len()];
        prism.turns.push(Turn {
            question: question.into(),
            answer: answer_for(question),
            reply: Reply::Done,
            vote: Vote::None,
        });
        prism
    }

    /// Asks `question`: the bubble now, the answer after a think, a step at a time.
    fn ask(&mut self, question: SharedString, cx: &mut Context<Self>) {
        if question.trim().is_empty() {
            return;
        }
        // An answer still streaming finishes at once.
        if let Some(last) = self.turns.last_mut() {
            last.reply = Reply::Done;
        }
        let answer = answer_for(&question);
        self.turns.push(Turn {
            question,
            answer,
            reply: Reply::Thinking,
            vote: Vote::None,
        });
        self.draft = SharedString::default();
        self.scroll.scroll_to_bottom();
        let total = units(answer);
        self._stream = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(THINK).await;
            let mut units = 0;
            loop {
                let more = this.update(cx, |prism, cx| {
                    // The app's reduce-motion setting over the OS's: the answer lands whole.
                    let reduce = cx.theme().motion.reduce_motion.resolve(cx.reduce_motion());
                    units = match reduce {
                        true => total,
                        false => (units + PER_STEP).min(total),
                    };
                    let Some(turn) = prism.turns.last_mut() else {
                        return false;
                    };
                    turn.reply = match units >= total {
                        true => Reply::Done,
                        false => Reply::Streaming { units },
                    };
                    prism.scroll.scroll_to_bottom();
                    cx.notify();
                    units < total
                });
                match more {
                    Ok(true) => cx.background_executor().timer(STEP).await,
                    Ok(false) | Err(_) => return,
                }
            }
        }));
        cx.notify();
    }

    /// The first page: the mark, a line, the suggestion chips.
    fn welcome(&self, cx: &mut Context<Self>) -> AnyElement {
        let store = self.app.read(cx).store.clone();
        let chips = PRISM_SUGGESTIONS.iter().enumerate().map(|(i, question)| {
            Button::new(("suggest", i), *question)
                .variant(Variant::Secondary)
                .on_click(cx.listener(move |prism, _, _, cx| prism.ask((*question).into(), cx)))
        });
        let page = div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .px(px(24.))
            .py(px(32.))
            .child(super::mark(&store, px(56.), cx))
            .child(
                Text::body("Prism")
                    .text_size(px(28.))
                    .font_weight(FontWeight::EXTRA_BOLD),
            )
            .child(Text::muted("Ask anything about building with Parallax."))
            .child(
                div()
                    .pt(px(12.))
                    .w_full()
                    .max_w(px(520.))
                    .child(Cluster::new(Space::Tight).justify_center().children(chips)),
            );
        ScrollView::new("prism-welcome")
            .flex_1()
            .child(div().min_h_full().flex().flex_col().child(page))
            .into_any_element()
    }

    /// One question and its answer, as far as it has come.
    fn turn(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let turn = &self.turns[at];
        let budget = match turn.reply {
            Reply::Thinking => 0,
            Reply::Streaming { units } => units,
            Reply::Done => usize::MAX,
        };
        let mut left = budget;
        let mut blocks: Vec<AnyElement> = Vec::new();
        for block in turn.answer.blocks {
            if left == 0 {
                break;
            }
            let (element, used) = block_element(block, left, cx);
            blocks.push(element);
            left -= used;
        }
        let question = div().flex().justify_end().child(
            div()
                .max_w(px(420.))
                .px(px(16.))
                .py(px(10.))
                .rounded(px(20.))
                .bg(palette.raised)
                .child(Text::body(turn.question.clone())),
        );
        let reply = match turn.reply {
            Reply::Thinking => div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(Spinner::new(("thinking", at)).accessibility_label("Prism is thinking"))
                .child(Text::muted("Thinking…"))
                .into_any_element(),
            Reply::Streaming { .. } => div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .children(blocks)
                // The typewriter's caret.
                .child(
                    div()
                        .w(px(9.))
                        .h(px(18.))
                        .rounded(px(2.))
                        .bg(palette.accent),
                )
                .into_any_element(),
            Reply::Done => div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .children(blocks)
                .child(self.footer(at, cx))
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(question)
            .child(reply)
            .into_any_element()
    }

    /// Under a finished answer: the sources chip and the actions.
    fn footer(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let turn = &self.turns[at];
        let faces = turn
            .answer
            .sources
            .iter()
            .map(|user| Avatar::new().src(store.user(*user).avatar.image.clone()));
        let text = plain(turn.answer);
        let question = turn.question.clone();
        let vote = turn.vote;
        let buttons = ACTIONS
            .iter()
            .enumerate()
            .map(|(i, (action, name, label))| {
                let (action, text, question) = (*action, text.clone(), question.clone());
                let on = matches!(action, Action::Vote(pick) if pick == vote);
                div()
                    .id(("prism-action", at * ACTIONS.len() + i))
                    .role(Role::Button)
                    .aria_label(*label)
                    .size(px(34.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(palette.raised_hover))
                    .child(icon(*name).size(px(18.)).color(match on {
                        true => palette.accent,
                        false => palette.muted,
                    }))
                    .on_click(cx.listener(move |prism, _, window, cx| {
                        match action {
                            Action::Copy => {
                                cx.write_clipboard(
                                    parallax::gpui::ClipboardKind::Standard,
                                    ClipboardItem::new_string(text.clone()),
                                );
                                state::toast("Copied to clipboard", window, cx);
                            }
                            Action::Regenerate => prism.ask(question.clone(), cx),
                            Action::Vote(pick) => {
                                if let Some(turn) = prism.turns.get_mut(at) {
                                    turn.vote = if turn.vote == pick { Vote::None } else { pick };
                                }
                                state::toast("Thanks for the feedback", window, cx);
                            }
                            Action::Share => state::toast("Link copied", window, cx),
                        }
                        cx.notify();
                    }))
            });
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .pl(px(4.))
                    .pr(px(12.))
                    .py(px(4.))
                    .rounded_full()
                    .border_1()
                    .border_color(palette.hairline)
                    .child(
                        AvatarGroup::new(("sources", at))
                            .size(AvatarSize::Custom(px(22.)))
                            .children(faces),
                    )
                    .child(
                        Text::caption(format!("{} sources", turn.answer.read))
                            .font_weight(FontWeight::BOLD),
                    ),
            )
            .child(div().flex().items_center().children(buttons))
            .into_any_element()
    }

    /// X's "Ask" bar, one row: attach, the field, the mode chip, then the mic while the draft is empty and send once
    /// there is something to send (X swaps them the same way).
    fn composer(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let draft = self.draft.clone();
        let round = |id: &'static str, name: &'static str, label: &'static str| {
            div()
                .id(id)
                .flex_none()
                .role(Role::Button)
                .aria_label(label)
                .size(px(36.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(palette.raised_hover))
                .child(icon(name).size(px(18.)).color(palette.text))
        };
        let last = match draft.trim().is_empty() {
            true => round("prism-mic", "mic", "Speak")
                .on_click(|_, window, cx| state::toast("Listening…", window, cx))
                .into_any_element(),
            false => Button::new("prism-send", "Send")
                .icon_only(Icon::ArrowUp)
                .variant(Variant::Primary)
                .on_click(cx.listener(move |prism, _, _, cx| prism.ask(draft.clone(), cx)))
                .into_any_element(),
        };
        div()
            .flex_none()
            .px(px(12.))
            .pt(px(8.))
            .pb(px(12.))
            .bg(palette.ground)
            .child(
                div()
                    .rounded_full()
                    .bg(palette.raised)
                    .border_1()
                    .border_color(palette.hairline)
                    .pl(px(4.))
                    .pr(px(6.))
                    .py(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(round("prism-attach", "paperclip", "Attach").on_click(
                        |_, window, cx| state::toast("Attachments come later", window, cx),
                    ))
                    .child(
                        div().flex_1().min_w_0().child(
                            TextField::new("prism-ask", self.draft.clone())
                                .placeholder("Ask Prism")
                                .reserve_helper(false)
                                .on_change(cx.listener(|prism, text: &SharedString, _, cx| {
                                    prism.draft = text.clone();
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        Select::new("prism-mode", Some(self.mode), MODES)
                            .width(104.)
                            .reserve_helper(false)
                            .on_change(cx.listener(|prism, mode: &Option<usize>, _, cx| {
                                prism.mode = mode.unwrap_or(0);
                                cx.notify();
                            })),
                    )
                    .child(last),
            )
            .into_any_element()
    }
}

impl Render for Prism {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let trailing = div()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(
                div()
                    .id("prism-new")
                    .role(Role::Button)
                    .aria_label("New chat")
                    .cursor_pointer()
                    .child(icon("square-pen").size(px(20.)).color(palette.text))
                    .on_click(cx.listener(|prism, _, _, cx| {
                        prism.turns.clear();
                        prism._stream = None;
                        cx.notify();
                    })),
            )
            .child(icon("history").size(px(20.)).color(palette.text))
            .into_any_element();
        let body = match self.turns.is_empty() {
            true => self.welcome(cx),
            false => {
                let turns: Vec<AnyElement> =
                    (0..self.turns.len()).map(|at| self.turn(at, cx)).collect();
                ScrollView::new("prism-chat")
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .child(
                        div()
                            .px(px(16.))
                            .py(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(28.))
                            .children(turns),
                    )
                    .into_any_element()
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(super::header(
                &self.app,
                cx.entity_id(),
                "Prism",
                None,
                Some(trailing),
                window,
                cx,
            ))
            .child(body)
            .child(self.composer(cx))
    }
}

/// The answer for `question`: the first row with one of its keywords in it, else the last (the fallback).
fn answer_for(question: &str) -> &'static Answer {
    let question = question.to_lowercase();
    PRISM_ANSWERS
        .iter()
        .find(|answer| answer.keys.iter().any(|key| question.contains(key)))
        .unwrap_or(&PRISM_ANSWERS[PRISM_ANSWERS.len() - 1])
}

/// A block's typewriter units: words, or lines in code.
fn block_units(block: &Block) -> usize {
    match block {
        Block::Heading(text) | Block::Para(text) => text.split_whitespace().count(),
        Block::Bullets(items) => items
            .iter()
            .map(|item| item.split_whitespace().count())
            .sum(),
        Block::Code(code) => code.lines().count(),
    }
}

fn units(answer: &Answer) -> usize {
    answer.blocks.iter().map(block_units).sum()
}

/// The first `n` words of `text`.
fn words(text: &str, n: usize) -> String {
    text.split_whitespace()
        .take(n)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The answer as plain text, for the clipboard.
fn plain(answer: &Answer) -> String {
    let lines: Vec<String> = answer
        .blocks
        .iter()
        .map(|block| match block {
            Block::Heading(text) | Block::Para(text) | Block::Code(text) => text.to_string(),
            Block::Bullets(items) => items
                .iter()
                .map(|item| format!("• {item}"))
                .collect::<Vec<_>>()
                .join("\n"),
        })
        .collect();
    lines.join("\n\n")
}

/// `block` drawn with at most `budget` of its units, and how many it used.
fn block_element(block: &Block, budget: usize, cx: &Context<Prism>) -> (AnyElement, usize) {
    let palette = Palette::of(cx);
    let used = block_units(block).min(budget);
    let element = match block {
        Block::Heading(text) => Text::body(words(text, used))
            .text_size(px(17.))
            .font_weight(FontWeight::EXTRA_BOLD)
            .into_any_element(),
        Block::Para(text) => Prose::new([words(text, used)]).into_any_element(),
        Block::Bullets(items) => {
            let mut left = used;
            let rows: Vec<AnyElement> = items
                .iter()
                .map_while(|item| {
                    (left > 0).then(|| {
                        let take = item.split_whitespace().count().min(left);
                        left -= take;
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(
                                div()
                                    .pt(px(8.))
                                    .child(div().size(px(5.)).rounded_full().bg(palette.text)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Prose::new([words(item, take)])),
                            )
                            .into_any_element()
                    })
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .pl(px(4.))
                .children(rows)
                .into_any_element()
        }
        Block::Code(code) => div()
            .rounded(px(12.))
            .border_1()
            .border_color(palette.hairline)
            .bg(palette.raised)
            .overflow_hidden()
            .child(
                div()
                    .px(px(12.))
                    .py(px(6.))
                    .flex()
                    .justify_between()
                    .border_b_1()
                    .border_color(palette.hairline)
                    .child(Text::caption("rust"))
                    .child(icon("copy").size(px(14.)).color(palette.muted)),
            )
            .child(
                div().px(px(12.)).py(px(10.)).flex().flex_col().children(
                    code.lines()
                        .take(used)
                        .map(|line| Text::mono(line.to_string())),
                ),
            )
            .into_any_element(),
    };
    (element, used)
}
