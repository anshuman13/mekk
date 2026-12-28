// The page of a new session: the box in the middle with where it works and how it starts, filled in as in the last session
// of the project. Nothing is made until its words are sent.
mod project;
pub mod rules;

use std::time::Duration;

use crate::theme::menu::Entry;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::above;
use super::head::{HEAD_H, mode_label, permission};
use super::transcript::timeline;
use super::{Composer, Transcript};
use crate::net::SavedSession;
use crate::protocol::Sending;
use crate::shell::wake::{self, Every, Scope};
use crate::sidebar::Places;
use crate::store::{Changed, How, Store};
use crate::theme::{Colors, Theme, kit, tokens};
use rules::{Choice, PERMISSIONS, PLACES, WAYS, chosen, permitted, replies};

// The most a name takes in the row of choices.
const NAME_W: Pixels = px(260.);

pub struct Start {
    store: Entity<Store>,
    composer: Entity<Composer>,
    // The projects stand open under their button, and what is typed over them.
    listing: bool,
    query: Entity<InputState>,
    places: Places,
    // By which the projects were used last.
    chats: Vec<SavedSession>,
    // Its account can get full, or room again, while the page stands open.
    _minute: Entity<Every>,
    _subs: Vec<Subscription>,
}

impl Start {
    pub fn new(store: Entity<Store>, composer: Entity<Composer>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search projects"));
        let subs = vec![
            cx.subscribe(&store, |s, store, changed: &Changed, cx| {
                let fresh = store.read(cx).fresh();
                if fresh.is_none_or(|f| f.starting.is_some()) {
                    s.listing = false;
                }
                if changed.all {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&query, window, |s, _, e: &InputEvent, window, cx| match e {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => s.pick_first(window, cx),
                _ => {}
            }),
        ];
        Self {
            store,
            composer,
            listing: false,
            query,
            places: Places::default(),
            chats: Vec::new(),
            _minute: wake::every(Duration::from_secs(60), Scope::Window, cx, |s, cx| {
                s.store.update(cx, |s, cx| s.read_fresh(cx));
            }),
            _subs: subs,
        }
    }

    // Closes what is open; the words have the keys again.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.listing = false;
        self.composer.update(cx, |c, cx| c.focus(window, cx));
        cx.notify();
    }

    pub fn bridge_state(&self, cx: &App) -> serde_json::Value {
        let Some(f) = self.store.read(cx).fresh() else {
            return serde_json::Value::Null;
        };
        serde_json::json!({
            "project": f.cwd,
            "copy": f.copy(),
            "how": f.how(),
            "starting": f.starting,
            "failed": f.failed,
            "projects": self.listing.then(|| self.shown(cx).into_iter().map(|r| r.name.clone()).collect::<Vec<_>>()),
        })
    }

    // A choice with a menu of two-line rows.
    fn menu(
        &self,
        id: &'static str,
        choices: &'static [Choice],
        now: &'static str,
        pick: fn(&'static str) -> How,
        more: Vec<Entry>,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let entries = choices.iter().map(|choice| {
            let store = self.store.clone();
            Entry::toggle(choice.label, choice.value == now, move |_, cx| {
                store.update(cx, |s, cx| s.choose(pick(choice.value), cx));
            })
            .about(choice.about)
        });
        trigger(id, chosen(choices, now).label, |button| {
            button
                .menu_above(entries.chain(more).collect())
                .back_to(&self.composer.read(cx).field(cx))
        })
    }
}

// A long name of a project ends in an ellipsis.
fn trigger(id: &'static str, label: impl Into<SharedString>, does: impl FnOnce(Button) -> Button) -> Div {
    div().flex().max_w(NAME_W).child(does(Button::new(id, label).quiet()))
}

impl Start {
    // What the session may do, under how it starts.
    fn permissions(&self, cx: &App) -> Entry {
        let how = self.store.read(cx).box_how();
        let now = permission(how.mode.as_deref(), how.review == Some(true));
        let label = PERMISSIONS
            .iter()
            .find(|p| p.value == now)
            .map_or(mode_label(Some(now)), |p| p.label);
        let entries = PERMISSIONS.iter().map(|p| {
            let store = self.store.clone();
            Entry::toggle(p.label, p.value == now, move |_, cx| {
                store.update(cx, |s, cx| s.settle(permitted(p.value), cx));
            })
            .about(p.about)
        });
        Entry::within(format!("Permission · {label}"), entries.collect())
    }

    // Why it did not start, over the box that still has the words.
    fn failed(&self, c: &Colors, cx: &Context<Transcript>) -> Option<Div> {
        let why = self.store.read(cx).fresh()?.failed.as_ref()?;
        let composer = self.composer.clone();
        let retry = kit::button("start-again", "Retry", c)
            .on_click(move |_, window, cx| composer.update(cx, |b, cx| b.start_again(window, cx)));
        let line = above::says(format!("Not started: {why}. Your words are kept."), c);
        Some(above::over_box(line.text_color(c.err).child(retry)))
    }
}

// In the box: where it works, how it starts and, in the menu of that, what it may do and how it writes.
impl Render for Start {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let Some(f) = self.store.read(cx).fresh() else {
            return div();
        };
        let (copies, place) = (f.info.copies, if f.copy() { "copy" } else { "project" });
        let way = chosen(WAYS, f.how().start.as_deref().unwrap_or("now")).value;
        let name = rules::name(&f.cwd).to_owned();
        let project = trigger("start-project", name, |b| {
            b.icon("folder")
                .on_click(cx.listener(|s, _, window, cx| s.list(window, cx)))
        });
        div()
            .flex()
            .min_w_0()
            .gap(tokens::SPACE_2)
            .child(
                div()
                    .relative()
                    .min_w_0()
                    .child(project)
                    .children(self.listing.then(|| self.projects(&c, window, cx))),
            )
            .when(copies, |d| {
                let pick = |v: &str| How {
                    place: Some(v.into()),
                    ..How::default()
                };
                d.child(self.menu("start-place", PLACES, place, pick, Vec::new(), cx))
            })
            .child({
                let pick = |v: &str| How {
                    start: Some(v.into()),
                    ..How::default()
                };
                let more = std::iter::once(self.permissions(cx).apart()).chain(replies(&self.store, cx));
                self.menu("start-way", WAYS, way, pick, more.collect(), cx)
            })
    }
}

fn title_bar(c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(HEAD_H)
        .px(tokens::SPACE_16)
        .border_b_1()
        .border_color(c.border)
        .text_size(tokens::TEXT_BODY)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_strong)
        .child("New session")
}

impl Transcript {
    // The page of a new chat, or while its words are on their way what the chat looks like with them.
    pub(super) fn new_page(&mut self, starting: Option<&str>, c: &Colors, cx: &mut Context<Self>) -> Div {
        if self.composer.update(cx, |b, cx| b.put_away(false, cx)) {
            self.box_.stale();
        }
        let page = div().flex().flex_col().size_full().bg(c.surf_bg);
        let Some(words) = starting else {
            self.wide = self.room.min(super::COLUMN);
            self.composer.update(cx, |b, cx| b.stand_in(self.wide, cx));
            let failed = self.start.read(cx).failed(c, cx);
            let middle = div().flex().flex_col().flex_1().min_h_0().justify_center().child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w(self.wide)
                    .mx_auto()
                    .children(self.account_line(cx))
                    .children(failed)
                    .child(self.box_.element(self.wide))
                    .children(self.account_question(cx)),
            );
            return page.child(title_bar(c)).child(middle);
        };
        self.wide = self.room.min(super::COLUMN);
        self.composer.update(cx, |b, cx| b.stand_in(self.wide, cx));
        let said = div()
            .flex()
            .flex_col()
            .w(self.wide)
            .mx_auto()
            .px(tokens::SPACE_16)
            .child(timeline::user(words, false, Sending::Taken, None, c))
            .child(
                div()
                    .text_size(tokens::TEXT_READING)
                    .text_color(c.fg_muted)
                    .child("Starting"),
            );
        page.child(title_bar(c))
            .child(div().flex_1().min_h_0().overflow_hidden().child(said))
            .child(div().w(self.wide).mx_auto().child(self.box_.element(self.wide)))
    }
}
