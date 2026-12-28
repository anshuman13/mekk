// Build overnight: what could stop the night, one question at a time, then when it stops and what happens once all is
// built. The answers go through question.rs, as those of a running build do.
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::BuildPage;
use super::super::parts::{box_foot, box_title, boxed, small};
use super::super::question::{AskCard, Reach, ask_card, choice_row, night_key};
use super::rules::{Opened, asked_by};
use crate::chat::markdown;
use crate::protocol::{BuildPlan, NightQuestion, PlanAct, PlanNight};
use crate::shell::away;
use crate::theme::kit::Tip;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, keys, kit, tokens};
use crate::time::clock_text;

// The stop times to pick from, the first one chosen. Any other is typed.
const MORNINGS: [&str; 2] = ["07:00", "08:00"];
const TIME_W: Pixels = px(72.);
const ALWAYS: &str = "\
- It starts looking when your own features are built or wait for you.
- It tries the built app, and reads what the reviews found and the open tasks on the Board.
- It adds one thing at a time, as its own feature, and says why.
- A bug or a small change is built and reviewed like your own features.
- A new feature or a new layout is drawn and planned first, then built too.
- It goes on until the stop time.";

pub(super) struct State {
    // Build overnight was pressed.
    on: bool,
    // The slug of the plan it is set for.
    plan: String,
    // The place of the stop time in `MORNINGS`, or after them for the one you type.
    at: usize,
    time: Entity<InputState>,
    // How many questions there were when it was pressed.
    asked: usize,
    // Finds more work once all is built.
    looks: bool,
    // What to look for.
    words: Entity<TextareaState>,
    // What it always does is unfolded.
    always: bool,
    _subs: [Subscription; 2],
}

impl State {
    pub fn new(window: &mut Window, cx: &mut Context<BuildPage>) -> Self {
        let time = cx.new(|cx| InputState::new(window, cx).placeholder("HH:MM"));
        let words = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 10)
                .placeholder("Write what to try and look for")
        });
        // Start depends on both.
        let changed = |ev: &InputEvent, cx: &mut Context<BuildPage>| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        };
        let subs = [
            cx.subscribe(&time, move |_, _, ev: &InputEvent, cx| changed(ev, cx)),
            cx.subscribe(&words, move |_, _, ev: &InputEvent, cx| changed(ev, cx)),
        ];
        Self {
            on: false,
            plan: String::new(),
            at: 0,
            time,
            asked: 0,
            looks: false,
            words,
            always: false,
            _subs: subs,
        }
    }

    // For another chat.
    pub fn clear(&mut self) {
        (self.on, self.looks, self.always) = (false, false, false);
        self.plan.clear();
    }

    // None while the typed time is none.
    fn until(&self, cx: &App) -> Option<String> {
        match MORNINGS.get(self.at) {
            Some(at) => Some((*at).to_owned()),
            None => clock_text(&self.time.read(cx).value()),
        }
    }
}

pub(in super::super) fn settle(q: &NightQuestion, answer: String) -> Reach {
    Reach::Plan(PlanAct::Settle {
        question: q.id.clone(),
        answer,
    })
}

// A command says itself what Allow does, so it has two buttons.
fn two(q: &NightQuestion) -> Option<[(SharedString, Reach); 2]> {
    match q.needs.answers.as_slice() {
        [yes, no] if q.kind == "command" => Some([yes, no].map(|a| (a.text.clone().into(), settle(q, a.text.clone())))),
        _ => None,
    }
}

impl BuildPage {
    pub(in super::super) fn evening_on(&self, plan: &BuildPlan) -> bool {
        let state = &self.plan_state.evening;
        state.on && state.plan == plan.slug && !plan.started && !plan.approved
    }

    // What Build overnight asks now.
    pub(in super::super) fn evening_question<'a>(&self, plan: &'a BuildPlan, cx: &App) -> Option<&'a NightQuestion> {
        self.evening_open(plan, cx).next().filter(|_| self.evening_on(plan))
    }

    // Those you have not just answered.
    fn evening_open<'a>(&self, plan: &'a BuildPlan, cx: &App) -> impl Iterator<Item = &'a NightQuestion> {
        let store = self.store.read(cx);
        plan.before
            .iter()
            .filter(move |q| store.held(&night_key(plan, q)).is_none())
    }

    // Beside Build all.
    pub(in super::super) fn overnight_button(plan: &BuildPlan, cx: &Context<Self>) -> AnyElement {
        let button = Self::button(
            "build-page-overnight",
            "Build overnight",
            plan.waits.is_some(),
            cx,
            |p, window, cx| p.open_evening(window, cx),
        );
        match &plan.waits {
            Some(why) => div()
                .id("build-overnight-waits")
                .child(button)
                .tip(why.clone())
                .into_any_element(),
            None => button,
        }
    }

    fn open_evening(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(plan) = self.plan_on() else { return };
        let (slug, more) = (plan.slug.clone(), plan.more.clone());
        let asked = self.evening_open(plan, cx).count();
        // The card stands on the first page.
        self.plan_state.leave();
        let state = &mut self.plan_state.evening;
        (state.on, state.asked) = (true, asked);
        if state.plan != slug {
            state.plan = slug;
            state.at = 0;
            state.time.update(cx, |f, cx| f.set_value("", window, cx));
            state.words.update(cx, |f, cx| f.set_value(more, window, cx));
        }
        self.scroll = ScrollHandle::new();
        cx.notify();
    }

    pub(super) fn evening_panel(&self, plan: &BuildPlan, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        if !self.evening_on(plan) {
            return None;
        }
        let next = match self.evening_question(plan, cx) {
            Some(q) => self.evening_asks(plan, q, c, cx),
            None => self.evening_set(plan, c, cx),
        };
        let ids = plan.before.iter().map(|q| night_key(plan, q)).collect();
        let panel = self.under_given(ids, Some(next), c, cx)?;
        Some(panel.mb(tokens::SPACE_24))
    }

    // "1 of 2": its questions, and the stop time after them.
    fn evening_step(&self, left: usize) -> String {
        let all = self.plan_state.evening.asked.max(left);
        if all == 0 {
            String::new()
        } else {
            format!("{} of {}", all - left + 1, all + 1)
        }
    }

    fn evening_cancel(&self, cx: &Context<Self>) -> AnyElement {
        Self::plain_button("build-evening-cancel", "Cancel", cx, |p, _, cx| {
            p.plan_state.evening.on = false;
            cx.notify();
        })
    }

    fn evening_asks(&self, plan: &BuildPlan, q: &NightQuestion, c: &Colors, cx: &Context<Self>) -> Div {
        let key = night_key(plan, q);
        self.rest.of(&key, cx);
        let name = asked_by(plan, q);
        let from = (!name.is_empty()).then(|| {
            let Some(n) = q.task else {
                return small(name.to_owned(), c.fg_muted).into_any_element();
            };
            let link = kit::more_link("build-evening-of", name.to_owned(), c)
                .debug_selector(|| "build-evening-of".into())
                .px_0()
                .on_click(cx.listener(move |p, _, _, cx| p.open_in_plan(Opened::Task(n), cx)));
            div().flex().child(link).into_any_element()
        });
        let two = two(q);
        let answers = two
            .is_none()
            .then(|| self.answers(&q.needs, q.kind == "question", c, cx));
        let buttons = match two {
            Some(two) => self.two_buttons(two, cx),
            None => self.answer_button(&q.needs, cx).into_iter().collect(),
        };
        let left = self.evening_open(plan, cx).count();
        let card = AskCard {
            from,
            after: self.evening_step(left),
            answers,
            buttons,
            end: Some(self.evening_cancel(cx)),
            wait: away::answer_wait(cx),
        };
        ask_card(&q.needs, card, c).children(self.not_sent(&key, c, cx))
    }

    // When the night ends, and what happens once all is built.
    fn evening_set(&self, plan: &BuildPlan, c: &Colors, cx: &Context<Self>) -> Div {
        let state = &self.plan_state.evening;
        let names = MORNINGS.into_iter().chain(["Another time"]);
        let times = names.enumerate().map(|(i, name)| {
            choice_row(("build-evening-at", i), name, "", state.at == i, c)
                .debug_selector(move || format!("build-evening-at-{i}"))
                .on_click(cx.listener(move |p, _, window, cx| {
                    let state = &mut p.plan_state.evening;
                    state.at = i;
                    if i == MORNINGS.len() {
                        state.time.update(cx, |f, cx| f.focus(window, cx));
                    }
                    cx.notify();
                }))
        });
        let own = (state.at == MORNINGS.len()).then(|| {
            div()
                .debug_selector(|| "build-evening-time".into())
                .w(TIME_W)
                .child(Input::new(&state.time))
        });
        let me = cx.weak_entity();
        let end = |label: &'static str, looks: bool| {
            let me = me.clone();
            Entry::toggle(label, state.looks == looks, move |_, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.plan_state.evening.looks = looks;
                    cx.notify();
                });
            })
        };
        let ends = menu::choose(
            "build-evening-end",
            vec![end("Stop", false), end("Find more work", true)],
        )
        .round();
        let battery = plan
            .battery
            .then(|| small("This Mac runs on its battery. Plug it in for the night.", c.fg_muted));
        boxed(c)
            .debug_selector(|| "build-evening".into())
            .child(box_title("Until when may it build?", self.evening_step(0), c))
            .child(div().flex().flex_col().mx(-tokens::SPACE_8).children(times))
            .children(own)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .font_weight(FontWeight::MEDIUM)
                    .child("When all is built")
                    .child(ends),
            )
            .children(state.looks.then(|| self.evening_words(c, cx)))
            .children(battery)
            .child(self.evening_foot(plan, cx))
    }

    // What to look for, and what a search does besides.
    fn evening_words(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let state = &self.plan_state.evening;
        let (focus, strong) = (c.focus, c.fg_strong);
        let sign = if state.always { "chevron-down" } else { "chevron-right" };
        let fold = div()
            .id("build-evening-always")
            .debug_selector(|| "build-evening-always".into())
            .flex()
            .self_start()
            .items_center()
            .gap(tokens::SPACE_4)
            .rounded(tokens::R_CONTROL)
            .tab_index(0)
            .key_context(keys::CONTROL)
            .focus_visible(move |d| d.bg(focus.opacity(0.1)))
            .text_color(c.fg_muted)
            .cursor_pointer()
            .hover(move |d| d.text_color(strong))
            .child("What it always does")
            .child(kit::icon(sign, tokens::ICON_SMALL, c.fg_muted))
            .on_click(cx.listener(|p, _, _, cx| {
                let state = &mut p.plan_state.evening;
                state.always = !state.always;
                cx.notify();
            }));
        let field = div()
            .debug_selector(|| "build-evening-words".into())
            .child(Textarea::new(&state.words));
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child("What should it look for?")
            .child(field)
            .child(fold)
            .children(state.always.then(|| markdown("build-evening-does", ALWAYS)))
    }

    fn evening_foot(&self, plan: &BuildPlan, cx: &Context<Self>) -> Div {
        let state = &self.plan_state.evening;
        let id = "build-evening-start";
        let until = state.until(cx);
        let words = state.words.read(cx).value().trim().to_owned();
        let more = state.looks.then_some(words);
        let why = match &until {
            None => Some("Write the time as HH:MM".to_owned()),
            Some(_) => plan.waits.clone(),
        };
        // It comes up where the last question was answered.
        let rests = self.rest.now(cx) || self.busy || more.as_ref().is_some_and(String::is_empty);
        let act = PlanAct::Approve {
            rev: plan.rev.clone(),
            night: until.map(|until| PlanNight { until, more }),
        };
        let off = rests || why.is_some();
        let start = Self::main_button(id, "Build overnight", off, cx, move |p, _, cx| {
            p.plan_act(act.clone(), cx, |p, ok, _| {
                if ok {
                    p.plan_state.evening.on = false;
                }
            });
        });
        let start = match why {
            Some(why) => div().id("build-evening-why").child(start).tip(why).into_any_element(),
            None => start,
        };
        box_foot(vec![self.evening_cancel(cx)], Some(start))
    }
}
