// Home and Needs you over the hub copy. On Home Mordin says what matters now (`front.rs`), with the tasks of today; Needs you (`inbox/`) is everything
// that waits for an answer, the morning brief first.
mod after;
mod ask_first;
mod brief;
mod day;
mod first;
mod front;
mod inbox;
mod kept;
mod list;
mod others;
mod plan;
mod plan_page;
mod rules;
mod same;
mod send;
mod sense;
mod today;
mod told;
mod trouble;

pub use day::late_for;
pub(crate) use first::sentence;
pub use inbox::is_slack_ask;
pub use others::{Elsewhere, OpenElsewhere};
pub use rules::has_time;
pub use send::{can_reply, draft_of};
pub use today::due_at;

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Map, json};

use super::rows::key;
use super::setup::Setup;
use super::tasks::actions::{self, Deed};
use super::tasks::pages::day_name;
use super::undo::{Back, Change};
use super::{Hub, look};
use crate::held::Field;
use crate::needs::Needs;
use crate::ops::data::PullRequest;
use crate::page_text::{self, PageText};
use crate::shell::history::{Spot, Top};
use crate::shell::wake::{self, Every, Reads, Scope};
use crate::sidebar::Page;
use crate::store::{Changed, Stale, Store};
use crate::theme::Rest;
use crate::theme::press::on;
use crate::theme::{Theme, keys, kit};
use crate::time::{clock, local, now_ms};
use kept::Kept;
use others::Others;
use plan_page::Planning;
use same::Batch;
use send::Sending;
use tilework_gpui::Breadcrumbs;
use today::{Today, today};
use trouble::Trouble;

actions!(home, [TickTask, StepOut]);

pub const CONTEXT: &str = "Home";
// Mordin looks at you, and blinks.
const BLINKS: Duration = Duration::from_secs(7);
const SHUT: Duration = Duration::from_millis(140);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("d", TickTask, Some("Home && !Input")),
        KeyBinding::new("escape", StepOut, Some(CONTEXT)),
    ]);
    cx.bind_keys(inbox::bindings());
}

// Asks the shell to show another page.
pub struct Go(pub Page);

// A task was ticked here: the shell shows its Undo.
pub struct Ticked(pub Deed);

// Something else was done here, and how the shell's Undo takes it back while it can.
pub struct Said {
    pub text: String,
    pub back: Option<Back>,
}

// Opens one meeting on the Meetings page, by its row key.
pub struct OpenMeeting(pub String);

// Opens the window that adds a task.
pub struct NewTask;

// Opens a pull request on its page, with the question before its merge.
pub struct OpenPull {
    pub dir: String,
    pub number: u64,
    pub merge: bool,
}

// Opens one task's sheet on the Tasks page.
pub struct OpenTask(pub Row);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Now,
    // What you told Mordin, and one of them.
    Told,
    Rule,
}

impl View {
    const ALL: [Self; 3] = [Self::Now, Self::Told, Self::Rule];

    fn name(self) -> &'static str {
        match self {
            Self::Now => "now",
            Self::Told => "told",
            Self::Rule => "rule",
        }
    }

    // The page it was opened from.
    fn out(self) -> Self {
        match self {
            Self::Rule => Self::Told,
            _ => Self::Now,
        }
    }
}

pub struct Home {
    pub focus: FocusHandle,
    hub: Entity<Hub>,
    needs: Entity<Needs>,
    setup: Entity<Setup>,
    store: Entity<Store>,
    kept: Kept,
    view: View,
    // Needs you shows in place of Home, and the room it has.
    on_needs: bool,
    pub room: Pixels,
    // Mordin's conversation, under the one that shows.
    pub ask: Option<AnyView>,
    inbox: inbox::Inbox,
    // Your own words for a session that asks.
    words: Entity<TextareaState>,
    // The lines of Home that are open, and the first thing on it.
    folds: HashSet<&'static str>,
    first_need: Option<String>,
    // The pull requests that are yours or wait for your review.
    pub pulls: Vec<PullRequest>,
    // What you asked Mordin just now, with what tells a new message from an old one, and what it was when it was drawn.
    pub said: Option<(AnyView, String)>,
    heard: Option<Option<String>>,
    // Mordin's eyes are shut.
    blinks: bool,
    _blink: Entity<Every>,
    // The plan that shows over the page.
    plan_on: Option<plan::On>,
    trouble: Trouble,
    // The name of Mordin's Mac was read since the app started.
    named: bool,
    // The reply that is written here, under the key of its ask.
    reply: Field<TextareaState>,
    writing: Option<Row>,
    // The group whose one reply is in that field instead.
    writing_all: Option<String>,
    sending: Vec<Sending>,
    // Asks whose reply is out and that the hub did not close yet.
    sent: Vec<String>,
    // Replies that go to several people at once.
    batches: Vec<Batch>,
    // The one of what you told Mordin that shows, and who or what was left out of what waits.
    open: String,
    left: HashSet<String>,
    rest: Rest,
    planning: Planning,
    // What the brief names on the other Macs and what ended, None until it was read.
    others: Others,
    // When you went through the morning, until its brief is here.
    going: Option<i64>,
    scroll: ScrollHandle,
    _subs: [Subscription; 8],
    _tick: Entity<Every>,
    look: Entity<Reads>,
}

impl EventEmitter<Go> for Home {}
impl EventEmitter<Ticked> for Home {}
impl EventEmitter<Said> for Home {}
impl EventEmitter<OpenMeeting> for Home {}
impl EventEmitter<OpenTask> for Home {}
impl EventEmitter<OpenPull> for Home {}
impl EventEmitter<NewTask> for Home {}
impl EventEmitter<OpenElsewhere> for Home {}

impl Home {
    pub fn new(
        (hub, store): (Entity<Hub>, Entity<Store>),
        (needs, setup): (Entity<Needs>, Entity<Setup>),
        dir: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tick = wake::every(Duration::from_secs(60), Scope::Mordin, cx, |h, cx| {
            h.look(cx);
            h.others.forget();
            cx.notify();
        });
        let blink = wake::every(BLINKS, Scope::Page(Page::Home), cx, Self::blink);
        let look = wake::reads(Scope::Mordin, cx, |h, cx| h.read_others(cx));
        let reply = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 8).placeholder("Your reply"));
        let words = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .placeholder("Answer in your own words...")
        });
        let change = cx.new(|cx| InputState::new(window, cx).placeholder("Change it to..."));
        let mut inbox = inbox::Inbox::default();
        inbox.change.input = Some(change.clone());
        Self {
            focus: cx.focus_handle(),
            _subs: [
                cx.subscribe(&store, |h, _, stale: &Stale, cx| {
                    if *stale == Stale::Waits {
                        h.others.late = true;
                        h.look.update(cx, Reads::due);
                    }
                }),
                // What the server said while the link was down is lost.
                cx.subscribe(&store, |h, _, changed: &Changed, cx| {
                    if changed.link {
                        h.others.late = true;
                        h.look.update(cx, Reads::due);
                    }
                }),
                cx.observe(&hub, |h, _, cx| {
                    h.look(cx);
                    if h.others.unread() {
                        h.read_others(cx);
                    }
                    h.see_asked(cx);
                    cx.notify();
                }),
                cx.observe(&needs, |h, _, cx| {
                    h.say_leaving(cx);
                    cx.notify();
                }),
                cx.observe(&setup, |h, _, cx| {
                    h.look(cx);
                    cx.notify();
                }),
                cx.subscribe(&reply, |h, _, ev: &InputEvent, cx| match ev {
                    InputEvent::Blur if h.writing.is_some() || h.writing_all.is_some() => h.reply.stash(cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                }),
                cx.subscribe(&words, |_, _, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::Change) {
                        cx.notify();
                    }
                }),
                cx.subscribe_in(&change, window, |h, _, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::PressEnter { .. }) {
                        h.change_draft(window, cx);
                    }
                }),
            ],
            hub,
            needs,
            setup,
            store,
            kept: Kept::open(dir),
            view: View::Now,
            on_needs: false,
            room: px(1200.),
            ask: None,
            inbox,
            words,
            folds: HashSet::new(),
            first_need: None,
            pulls: Vec::new(),
            said: None,
            heard: None,
            blinks: false,
            _blink: blink,
            plan_on: None,
            trouble: Trouble::default(),
            named: false,
            reply: Field::new(reply),
            writing: None,
            writing_all: None,
            sending: Vec::new(),
            sent: Vec::new(),
            batches: Vec::new(),
            open: String::new(),
            left: HashSet::new(),
            rest: Rest::default(),
            planning: Planning::default(),
            others: Others::default(),
            going: None,
            scroll: ScrollHandle::new(),
            _tick: tick,
            look,
        }
    }

    fn blink(&mut self, cx: &mut Context<Self>) {
        self.blinks = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHUT).await;
            let _ = this.update(cx, |h, cx| {
                h.blinks = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn now(&self, cx: &App) -> Today {
        let hub = self.hub.read(cx);
        today(hub.rows("items"), hub.rows("meetings"), hub.rows("briefs"), now_ms())
    }

    fn edit(&mut self, row: &Row, patch: serde_json::Value, cx: &mut Context<Self>) {
        let Ok(patch) = serde_json::from_value::<Map<_, _>>(patch) else {
            return;
        };
        let row = row.clone();
        self.hub.update(cx, |h, cx| h.update(row, patch, cx));
    }

    // Writes what an action does and hands its Undo to the shell.
    fn act(&mut self, deed: Deed, cx: &mut Context<Self>) {
        self.hub.update(cx, |hub, cx| hub.apply(&deed.changes, cx));
        cx.emit(Ticked(deed));
        cx.notify();
    }

    fn tick(&mut self, r: &Row, cx: &mut Context<Self>) {
        let deed = actions::done(r, self.hub.read(cx).rows("items"), now_ms());
        self.act(deed, cx);
    }

    // Puts `k` off until `at`. `rows`, the asks or the task it is about, are put off on every device, the rest only here.
    // `by` is when the answer is needed.
    fn put_off(&mut self, k: &str, name: &str, rows: &[Row], (at, by): (i64, Option<i64>), cx: &mut Context<Self>) {
        let now = now_ms();
        let day = match day_name(at, now).as_str() {
            "Today" => String::new(),
            "Tomorrow" => "tomorrow ".into(),
            day => format!("on {day} "),
        };
        let by = by.filter(|by| *by > at && local(*by).date() == local(now).date());
        let before = by.map_or_else(String::new, |by| format!(", before {}", first::hour_word(by)));
        let said = format!("{name} comes back {day}at {}{before}", clock(at));
        if !rows.is_empty() {
            let off = |r| Change::new("items", r, json!({ "snoozed_until": at }));
            let changes = rows.iter().map(off).collect();
            return self.act_on(k, Deed { said, changes }, cx);
        }
        let (home, key) = (cx.weak_entity(), k.to_owned());
        let back = move |cx: &mut App| {
            let _ = home.update(cx, |h, cx| {
                h.kept.away.remove(&key);
                h.kept.save(now_ms());
                cx.notify();
            });
        };
        self.say_done(k, said, Some(std::rc::Rc::new(back)), cx);
        self.kept.away.insert(k.to_owned(), at);
        self.kept.save(now);
        cx.notify();
    }

    fn show(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.view = view;
        self.say_leaving(cx);
        Top::default().put(&self.scroll);
        self.focus.focus(window, cx);
        cx.notify();
    }

    // Which of the two pages the window shows, if any.
    pub fn on_page(&mut self, page: Page, cx: &mut Context<Self>) {
        let needs = page == Page::Needs;
        if self.on_needs && !needs {
            self.stash_reply(cx);
            self.inbox.done = None;
        }
        if page != Page::Home {
            self.heard = None;
            self.plan_on = None;
        }
        self.on_needs = needs;
        self.say_leaving(cx);
        cx.notify();
    }

    // The page was asked for again while it shows.
    pub fn to_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.on_needs {
            self.inbox.later = false;
            return self.choose(None, window, cx);
        }
        self.show(View::Now, window, cx);
    }

    fn step_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.plan_on.is_some() {
            self.close_plan(cx);
        } else if self.on_needs && !self.focus.is_focused(window) {
            self.focus.focus(window, cx);
        } else if self.on_needs || self.view == View::Now {
            cx.propagate();
        } else {
            self.show(self.view.out(), window, cx);
        }
    }

    // The page and where it is scrolled to, for Back and Forward.
    pub fn place(&self) -> Spot {
        if self.on_needs {
            let k = self.inbox.sel.as_deref().unwrap_or_default();
            return Spot::new(&[k], Top::default());
        }
        let item: &[&str] = match self.view {
            View::Now => &[],
            View::Told => &[self.view.name()],
            View::Rule => &[self.view.name(), &self.open],
        };
        Spot::new(item, Top::of(&self.scroll))
    }

    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.on_needs {
            let k = spot.parts().first().filter(|k| !k.is_empty()).map(|k| (*k).to_owned());
            if k != self.inbox.sel {
                self.choose(k, window, cx);
            }
            return true;
        }
        let named = |v: &View| spot.parts().first().is_some_and(|name| v.name() == *name);
        self.view = View::ALL.into_iter().find(named).unwrap_or(View::Now);
        if let Some(open) = spot.parts().get(1) {
            self.open = (*open).to_owned();
        }
        spot.top.put(&self.scroll);
        cx.notify();
        true
    }

    // What a chat reads of it.
    pub fn page_text(&self, cx: &App) -> PageText {
        let t = self.now(cx);
        if self.on_needs {
            let (keys, later) = self.listed(&t, cx).unwrap_or_default();
            let line = |k: &String| {
                let card = self.card(k, &t, cx)?;
                Some([card.title, card.line, card.said].join(" | "))
            };
            let later: Vec<String> = later.into_iter().map(|l| l.0).collect();
            let shows = self.inbox.sel.clone().unwrap_or_default();
            return PageText::new("Needs you")
                .on(&line(&shows).unwrap_or_default())
                .list("To answer", keys.iter().filter_map(line))
                .list("Later", later.iter().filter_map(line));
        }
        let calls = self.needs.read(cx).calls().unwrap_or_default().iter();
        let late = |r: &&Row| crate::hub::tasks::pages::late(r, now_ms()).is_some();
        let (late, tasks): (Vec<&Row>, Vec<&Row>) = t.tasks.values().partition(late);
        PageText::new("Home")
            .list("Chats that need you", calls.map(|c| format!("{}: {}", c.title, c.text)))
            .list("Late", late.into_iter().map(page_text::row))
            .list("Tasks of today", tasks.into_iter().map(page_text::row))
            .list("Meetings of today", t.all.iter().map(page_text::row))
            .fact(
                "Morning brief",
                t.briefs.iter().map(|b| text(b, "text")).collect::<Vec<_>>().join("\n"),
            )
    }

    pub fn bridge_state(&self, cx: &App) -> serde_json::Value {
        let t = self.now(cx);
        let (keys, later) = self.listed(&t, cx).unzip();
        json!({
            "view": self.view.name(),
            "needs": keys,
            "later": later,
            "shows": self.inbox.sel,
            "done": self.inbox.done.as_ref().map(|d| &d.said),
            "rows": Self::rows_state(&t),
            "open": self.open,
            "batches": self.batches_state(),
            "sending": self.sending.len(),
            "writing": self.writing.as_ref().map(|r| text(r, "id")),
            "brief": Self::brief_lines(&t).iter().map(|l| &l.key).collect::<Vec<_>>(),
            "started": self.kept.started,
            "plan": self.plan_state(&t, cx),
            "unsaved": self.planning.failed.iter().map(|c| key(&c.row)).collect::<Vec<_>>(),
        })
    }

    // What you told Mordin, on a page of its own behind Home.
    fn told_view(&mut self, name: String, body: Div, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let mut path =
            Breadcrumbs::new("home-path").step("Home", on(cx, |h, window, cx| h.show(View::Now, window, cx)));
        if self.view == View::Rule {
            path = path.step(told::TITLE, on(cx, |h, window, cx| h.show(View::Told, window, cx)));
        }
        let page = kit::page(("home", self.view as usize), body).track_scroll(&self.scroll);
        look::page()
            .child(look::page_head(&c).child(path.here(name)))
            .child(div().flex_1().min_h_0().child(page))
    }
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let now = now_ms();
        let page = match self.view {
            _ if self.on_needs => self.needs_page(window, cx),
            View::Now => self.front_page(now, cx),
            View::Told => {
                let body = self.told_page(&c, cx);
                self.told_view(told::TITLE.into(), body, cx)
            }
            View::Rule => {
                let (name, body) = self.rule_page(&c, cx);
                self.told_view(name, body, cx)
            }
        };
        let plan = self.plan_window(now, cx);
        let (context, scroll) = if self.on_needs {
            (inbox::CONTEXT, &self.inbox.body)
        } else {
            (CONTEXT, &self.scroll)
        };
        keys::over(div().id("home-page"), context, Some(scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(|h, _: &StepOut, window, cx| h.step_out(window, cx)))
            .on_action(cx.listener(|h, _: &inbox::NextNeed, window, cx| h.step_need(1, window, cx)))
            .on_action(cx.listener(|h, _: &inbox::PrevNeed, window, cx| h.step_need(-1, window, cx)))
            .size_full()
            .child(page)
            .children(plan)
    }
}
