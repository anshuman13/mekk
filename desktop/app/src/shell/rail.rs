// The cards at the right of a session: what it is doing and where, its changes, its files and its terminal.
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::Value;

use super::{ToggleTerminal, away};
use crate::chat::composer::stopped_last;
use crate::chat::{Build, Stand, head, later};
use crate::protocol::LiveChat;
use crate::settings::prefs::{self, Prefs};
use crate::sidebar::{Page, Sidebar};
use crate::store::{Changed, Store};
use crate::theme::kit::Tip as _;
use crate::theme::{Colors, Theme, file_icon, kit, tokens};
use crate::time::now_ms;
use crate::workspace::Workspace;

pub const W: Pixels = px(396.);
// With less than this the chat keeps the whole page.
pub const LEAST: Pixels = px(900.);
const PROPERTY_H: Pixels = px(36.);
const LABEL_W: Pixels = px(95.);
// How many files a card lists, and lines of the terminal.
const MOST: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Running,
    Needs,
    Failed,
    Warn,
    Idle,
}

// What the open chat is doing, in words and a tone. A chat with a build says what the build's list says, but for a turn
// of its own while the build does not run.
pub fn header_state(c: &LiveChat, build: Option<Stand>) -> (String, Tone) {
    let agents = c.rest.get("agentList").and_then(Value::as_array).map_or(0, Vec::len);
    let run = c.rest.get("run").filter(|r| r.is_object());
    if c.pending > 0 {
        let words = build.map_or("Needs you", |_| Stand::Waiting.word());
        return (words.into(), Tone::Needs);
    }
    if let Some(at) = c.later {
        return (later::row(at, now_ms()), Tone::Idle);
    }
    if c.failed {
        return ("Failed".into(), Tone::Failed);
    }
    if c.stalled {
        return ("No activity for 10 min".into(), Tone::Failed);
    }
    let of_build = |b: Stand, tone| (b.words(), tone);
    match build {
        Some(b @ Stand::Running) => return of_build(b, Tone::Running),
        Some(b @ Stand::Pausing(_)) => return of_build(b, Tone::Warn),
        _ if c.running => return ("Working".into(), Tone::Running),
        Some(b @ (Stand::Waiting | Stand::Blocked)) => return of_build(b, Tone::Needs),
        Some(b @ Stand::Done) if agents == 0 => return of_build(b, Tone::Idle),
        _ => {}
    }
    if agents > 0 {
        let noun = if agents == 1 { "agent" } else { "agents" };
        return (format!("Running · {agents} {noun}"), Tone::Running);
    }
    if let Some(run) = run {
        if run["state"] == "paused" {
            return match run["why"].as_str() {
                // The build's own word says that you did.
                Some("Paused by you") => (Stand::Paused.word().into(), Tone::Warn),
                Some(why) if !why.is_empty() => (format!("Paused · {why}"), Tone::Warn),
                _ => ("Paused".into(), Tone::Warn),
            };
        }
        // Its tasks have agents of their own, so the chat itself is idle.
        if run["engine"] == true {
            let words = if run["needsYou"] == true {
                ("Build needs you", Tone::Needs)
            } else {
                ("Build running", Tone::Running)
            };
            return (words.0.into(), words.1);
        }
        return ("Waiting for the next round".into(), Tone::Idle);
    }
    ("Idle".into(), Tone::Idle)
}

// A branch's name without what a chat's own branch adds to it: "chat/" and the number at its end.
fn short_branch(name: &str) -> &str {
    let short = name.strip_prefix("chat/").unwrap_or(name);
    match short.rsplit_once('-') {
        Some((words, n)) if !words.is_empty() && n.len() >= 6 && n.bytes().all(|b| b.is_ascii_digit()) => words,
        _ => short,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Card {
    Properties,
    Changes,
    Files,
    Terminal,
}

pub struct Rail {
    store: Entity<Store>,
    sidebar: Entity<Sidebar>,
    build: Entity<Build>,
    workspace: Entity<Workspace>,
    folded: Vec<Card>,
    _subs: Vec<Subscription>,
}

impl Rail {
    pub fn new(
        store: Entity<Store>,
        sidebar: Entity<Sidebar>,
        build: Entity<Build>,
        workspace: Entity<Workspace>,
        cx: &mut Context<Self>,
    ) -> Self {
        let (changes, files, terminal) = {
            let w = workspace.read(cx);
            (w.changes.clone(), w.explorer.clone(), w.terminal.clone())
        };
        Self {
            _subs: vec![
                cx.subscribe(&store, |_, _, changed: &Changed, cx| {
                    if changed.chat() || changed.live {
                        cx.notify();
                    }
                }),
                cx.observe(&build, |_, _, cx| cx.notify()),
                cx.observe(&changes, |_, _, cx| cx.notify()),
                cx.observe(&files, |_, _, cx| cx.notify()),
                cx.observe(&terminal, |_, _, cx| cx.notify()),
            ],
            store,
            sidebar,
            build,
            workspace,
            folded: vec![Card::Files],
        }
    }

    fn open(&self, page: Page, cx: &mut App) {
        self.sidebar.update(cx, |s, cx| s.open_page(page, cx));
    }

    fn card(
        &self,
        card: Card,
        label: &'static str,
        more: Option<AnyElement>,
        rows: Vec<AnyElement>,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let folded = self.folded.contains(&card);
        let arrow = if folded { "fold-shut" } else { "fold-open" };
        let name = div()
            .id(label)
            .flex()
            .flex_1()
            .items_center()
            .gap(tokens::SPACE_6)
            .h_full()
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.fg_muted)
            .cursor_pointer()
            .child(label)
            .child(kit::icon(arrow, tokens::ICON_SMALL, c.fg_muted))
            .on_click(cx.listener(move |r, _, _, cx| {
                match folded {
                    true => r.folded.retain(|f| *f != card),
                    false => r.folded.push(card),
                }
                cx.notify();
            }));
        div()
            .px(tokens::SPACE_12)
            .py(tokens::SPACE_6)
            .rounded(tokens::R_CONTROL)
            .border_1()
            .border_color(c.border)
            .bg(c.background_lane_card)
            .child(div().flex().items_center().h(tokens::H_LIST).child(name).children(more))
            .children((!folded).then_some(rows).into_iter().flatten())
    }

    fn see(
        id: &'static str,
        text: &'static str,
        c: &Colors,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let on = c.fg;
        div()
            .id(id)
            .text_color(c.fg_muted)
            .cursor_pointer()
            .hover(move |d| d.text_color(on))
            .child(text)
            .on_click(move |_, window, cx| run(window, cx))
            .into_any_element()
    }

    fn file_row(id: String, name: &str, dir: bool, c: &Colors) -> Stateful<Div> {
        let hover = c.list_hover;
        div()
            .id(SharedString::from(id))
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .h(tokens::SPACE_32)
            .mx(-tokens::SPACE_8)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(file_icon::icon(name, dir, false))
            .child(div().flex_1().min_w_0().truncate().child(name.to_owned()))
    }

    fn properties(&self, c: &Colors, cx: &App) -> Vec<AnyElement> {
        let store = self.store.read(cx);
        let session = store.box_session();
        let live = store.chats.live.iter().find(|l| l.id == store.chat_id());
        let (text, tone) = if away::is(cx) {
            ("No answer".into(), Tone::Failed)
        } else if !store.chats.pending.is_empty() {
            ("Needs you".into(), Tone::Needs)
        } else if session.compacting == Some(true) {
            ("Compacting".into(), Tone::Running)
        } else if let Some(l) = live {
            header_state(l, self.build.read(cx).stand())
        } else if session.running == Some(true) {
            ("Working".into(), Tone::Running)
        } else {
            ("Idle".into(), Tone::Idle)
        };
        // A session at rest after a turn says how that ended.
        let text = match store.chats.shown() {
            events if tone != Tone::Idle || text != "Idle" || events.is_empty() => text,
            events if stopped_last(events) => "Stopped".into(),
            _ => "Finished".into(),
        };
        let (mark, color) = match tone {
            Tone::Running => ("mark-half", c.modified),
            Tone::Needs => ("mark-question", c.modified),
            Tone::Failed => ("mark-failed", c.err),
            Tone::Warn => ("debug-pause", c.modified),
            Tone::Idle if text == "Finished" => ("mark-done", c.accent),
            Tone::Idle => ("mark-empty", c.fg_muted),
        };
        let row = |label: &'static str, icon: Svg, value: String, tip: String| {
            div()
                .flex()
                .items_center()
                .h(PROPERTY_H)
                .child(div().flex_none().w(LABEL_W).text_color(c.fg_muted).child(label))
                .child(
                    div()
                        .id(label)
                        .flex()
                        .min_w_0()
                        .items_center()
                        .gap(tokens::SPACE_8)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.fg_strong)
                        .child(icon.flex_none())
                        .child(div().min_w_0().truncate().child(value))
                        .tip(tip),
                )
                .into_any_element()
        };
        let cwd = session.cwd.clone().unwrap_or_default();
        let folder = cwd
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        let small = |name| kit::icon(name, tokens::ICON, c.fg_muted);
        let mut rows = vec![row("Status", kit::icon(mark, tokens::ICON, color), text.clone(), text)];
        if !folder.is_empty() {
            rows.push(row("Folder", small("folder"), folder, cwd));
        }
        if let Some((name, after)) = head::branch(session) {
            let full = head::branch_text(session).unwrap_or_default();
            rows.push(row(
                "Branch",
                small("git-branch"),
                format!("{}{after}", short_branch(name)),
                full,
            ));
        }
        rows
    }

    fn changes(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let changes = self.workspace.read(cx).changes.clone();
        let read = changes.read(cx);
        let files = read.status.as_ref().map(|s| s.files.clone()).unwrap_or_default();
        if files.is_empty() {
            return None;
        }
        let rows = files.iter().take(MOST).map(|f| {
            let (add, del) = read.lines_of(&f.path);
            let name = f.path.rsplit('/').next().unwrap_or(&f.path);
            let count = |n: usize, sign: &str, color: Hsla| {
                (n > 0).then(|| div().text_color(color).child(format!("{sign}{n}")))
            };
            let path = f.path.clone();
            Self::file_row(format!("rail-change-{path}"), name, false, c)
                .children(count(add, "+", c.ok))
                .children(count(del, "-", c.err))
                .tip(path.clone())
                .on_click(cx.listener(move |r, _, _, cx| {
                    r.open(Page::Changes, cx);
                    let changes = r.workspace.read(cx).changes.clone();
                    changes.update(cx, |ch, cx| ch.open_file(path.clone(), cx));
                }))
                .into_any_element()
        });
        let rows = rows.collect();
        let sidebar = self.sidebar.clone();
        let more = Self::see("rail-changes", "See all", c, move |_, cx| {
            sidebar.update(cx, |s, cx| s.open_page(Page::Changes, cx))
        });
        Some(self.card(Card::Changes, "Changes", Some(more), rows, c, cx))
    }

    fn files(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let explorer = self.workspace.read(cx).explorer.clone();
        let rows = explorer
            .read(cx)
            .rows
            .iter()
            .filter(|r| r.depth == 0)
            .take(MOST)
            .cloned();
        let rows = rows.collect::<Vec<_>>().into_iter().map(|row| {
            let explorer = explorer.clone();
            Self::file_row(format!("rail-file-{}", row.path), &row.name, row.dir, c)
                .on_click(cx.listener(move |r, _, _, cx| {
                    r.open(Page::Files, cx);
                    explorer.update(cx, |e, cx| e.show_row(&row, cx));
                }))
                .into_any_element()
        });
        let rows = rows.collect();
        let sidebar = self.sidebar.clone();
        let more = Self::see("rail-files", "See all", c, move |_, cx| {
            sidebar.update(cx, |s, cx| s.open_page(Page::Files, cx))
        });
        self.card(Card::Files, "Files", Some(more), rows, c, cx)
    }

    fn terminal(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let lines = self.workspace.read(cx).terminal.read(cx).last_lines(MOST, cx);
        let rows = lines.into_iter().map(|line| {
            div()
                .truncate()
                .font_family(tokens::FONT_CODE)
                .child(line)
                .into_any_element()
        });
        let rows = rows.collect();
        let more = Self::see("rail-terminal", "Open", c, |window, cx| {
            window.dispatch_action(Box::new(ToggleTerminal), cx)
        });
        self.card(Card::Terminal, "Terminal", Some(more), rows, c, cx)
    }
}

impl Render for Rail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let hidden = Prefs::of(cx).rail_hidden;
        let toggle = kit::icon_button("rail-toggle", "Session details", "layout-sidebar-right", &c)
            .debug_selector(|| "rail-toggle".into())
            .rounded_full()
            .when(!hidden, |d| d.bg(c.list_selected))
            .tip(if hidden { "Show details" } else { "Hide details" })
            .on_click(|_, _, cx| {
                let mut p = Prefs::of(cx).clone();
                p.rail_hidden = !p.rail_hidden;
                prefs::apply(p, cx);
            });
        let bar = div().flex().flex_none().justify_end().py(tokens::SPACE_8).child(toggle);
        if hidden {
            return div().pr(tokens::SPACE_8).child(bar).into_any_element();
        }
        let properties = self.properties(&c, cx);
        let cards = [
            Some(self.card(Card::Properties, "Properties", None, properties, &c, cx)),
            self.changes(&c, cx),
            Some(self.files(&c, cx)),
            Some(self.terminal(&c, cx)),
        ];
        div()
            .id("rail")
            .flex()
            .flex_col()
            .w(W)
            .h_full()
            .pr(tokens::SPACE_8)
            .pb(tokens::SPACE_8)
            .overflow_y_scroll()
            .text_size(tokens::TEXT_SMALL)
            .child(bar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_8)
                    .children(cards.into_iter().flatten()),
            )
            .into_any_element()
    }
}
