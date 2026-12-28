// ⌘K, ⇧⌘P or F1: the command menu, over every page. Empty, it has the sessions that need you or work and then every
// command by what it does, with its keys. A typed text finds commands, open and saved sessions, open tasks, meetings, Library
// pages and routines. When nothing fits it offers to ask Mordin or to start a session with the words. Under them one row adds
// the text as a task, and the last one takes it to the Search page.
// Up/Down pick, Enter runs, Escape closes and gives the keys back.
pub mod rules;

use std::path::{Path, PathBuf};

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row as HubRow, text};
use serde_json::{Value, json};

use crate::hub::Hub;
use crate::hub::board::rules::{CARD, is_canceled};
use crate::hub::jobs::rules::job_name;
use crate::hub::meetings::rules::starts;
use crate::hub::plan::split_estimate;
use crate::hub::rows::{finished, live, meeting_title, shown_title};
use crate::hub::search::rules::{Kind as Hit, is_task};
use crate::hub::tasks::capture::parse_capture;
use crate::hub::wiki::rules::page_title;
use crate::shell::over_h;
use crate::sidebar::parts::sign;
use crate::sidebar::{ChatName, PAGES, Page, RowState, page_icon};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::local;
use rules::{Command, Kind, MAX_ROWS, Row, rank_commands, remember};

const FILE: &str = "gpui-palette.json";

// The ids of the rows that take the text, before it.
pub const ASK: &str = "ask:";
pub const START: &str = "start:";
pub const EVERYTHING: &str = "everything:";
pub const ADD: &str = "add:";
pub const NEW_IN: &str = "newIn:";

// A picked command's id for the shell to run: `page:<name>`, `chat:<id>` of an open chat, `saved:<session>`,
// `hit:<kind>:<profile>:<id>` of a hub row, `everything:<text>`, `add:<text>` or a
// workbench action.
pub struct Run(pub String);

// The palette closed, picked or not.
pub struct Closed;

pub struct Palette {
    pub open: bool,
    pub picked: usize,
    commands: Vec<Command>,
    // Mordin does not answer.
    away: bool,
    recent: Vec<String>,
    // The rows for the text in the field.
    shown: Vec<Row>,
    path: PathBuf,
    input: Entity<InputState>,
    scroll: ScrollHandle,
    back: Option<FocusHandle>,
    _sub: Subscription,
}

impl EventEmitter<Run> for Palette {}
impl EventEmitter<Closed> for Palette {}

fn cmd(kind: Kind, id: impl Into<String>, label: impl Into<String>, icon: &'static str) -> Command {
    Command {
        id: id.into(),
        label: label.into(),
        key: None,
        kind,
        icon,
        state: None,
        more: String::new(),
    }
}

fn found(kind: Kind, id: String, label: String, icon: &'static str, more: String) -> Command {
    Command {
        more,
        ..cmd(kind, id, label, icon)
    }
}

// What can be started, also in each of the other `projects` (name and folder), every page and what can be shown, then
// the sessions.
pub fn commands(projects: Vec<(String, String)>, chats: Vec<ChatName>) -> Vec<Command> {
    let act = |kind: Kind, id: &str, label: &str, icon: &'static str, key: &'static str| Command {
        key: Some(key).filter(|k| !k.is_empty()),
        ..cmd(kind, id, label, icon)
    };
    let mut out = vec![act(Kind::New, "newChat", "New session", "edit", "⌘N")];
    out.extend(projects.into_iter().map(|(name, cwd)| {
        let label = format!("New session in {name}");
        cmd(Kind::New, format!("{NEW_IN}{cwd}"), label, "folder")
    }));
    out.extend([
        act(Kind::New, "addTask", "Add task", "add", ""),
        act(Kind::Page, "nextChat", "Next session that needs you", "inbox", "⇧⌘N"),
        act(Kind::Page, "file", "File", "file", "⌘P"),
        act(Kind::Page, "findInFiles", "Find in files", "search", "⇧⌘F"),
        // The session with the keys in the message box.
        act(Kind::Page, "composer", "Session", "comment", "⇧⌘Space"),
        act(Kind::Page, "back", "Back", "arrow-left", "⌘["),
        act(Kind::Page, "forward", "Forward", "arrow-right", "⌘]"),
    ]);
    // Find in files and Terminal are there with their keys.
    let pages = PAGES
        .iter()
        .filter(|(page, _)| !matches!(page, Page::Search | Page::Terminal));
    out.extend(pages.map(|(page, title)| {
        let key = if *page == Page::Settings { "⌘," } else { "" };
        act(
            Kind::Page,
            &format!("page:{}", page.name()),
            title,
            page_icon(*page),
            key,
        )
    }));
    out.extend([
        act(Kind::View, "terminal", "Terminal", "terminal", "⌘J"),
        act(Kind::View, "sidebar", "Sidebar", "layout-sidebar-left", "⌘B"),
        act(Kind::View, "told", "What to tell you about", "bell", ""),
    ]);
    out.extend(chats.into_iter().map(|c| Command {
        state: c.state,
        ..found(Kind::Chat, c.command(), c.title, "comment", c.project)
    }));
    out
}

// A task's title without its estimate, as the Tasks page shows it.
fn task_label(r: &HubRow) -> String {
    let title = shown_title(r);
    let (plain, _) = split_estimate(&title);
    if plain.is_empty() { title } else { plain }
}

// The hub's open tasks, meetings with the latest first, Library pages and routines.
pub fn hub_commands(hub: &Hub) -> Vec<Command> {
    let hit = |kind: Kind, of: Hit, r: &HubRow, label: String, more: String| {
        let id = format!("hit:{}:{}:{}", of.name(), text(r, "profile"), text(r, "id"));
        let icon = match kind {
            Kind::Task => "mark-empty",
            Kind::Meeting => "calendar",
            Kind::Library => "book",
            _ => "sync",
        };
        found(kind, id, label, icon, more)
    };
    let tasks = hub.rows("items").iter();
    let tasks = tasks.filter(|r| is_task(r) && !finished(r) && !is_canceled(r));
    let mut out: Vec<Command> = tasks
        .map(|r| {
            let card = text(r, "status") == CARD;
            let (of, more) = if card { (Hit::Board, "Board") } else { (Hit::Task, "") };
            hit(Kind::Task, of, r, task_label(r), more.to_owned())
        })
        .collect();
    let mut meetings: Vec<&HubRow> = live(hub.rows("meetings")).collect();
    meetings.sort_by_key(|m| std::cmp::Reverse(starts(m)));
    out.extend(meetings.into_iter().map(|m| {
        let day = starts(m)
            .map(|s| crate::time::day(s, crate::time::now_ms()))
            .unwrap_or_default();
        hit(Kind::Meeting, Hit::Meeting, m, meeting_title(m), day)
    }));
    out.extend(live(hub.rows("pages")).map(|p| hit(Kind::Library, Hit::Wiki, p, page_title(p), String::new())));
    out.extend(live(hub.rows("jobs")).map(|j| hit(Kind::Routine, Hit::Job, j, job_name(j), String::new())));
    out
}

fn load(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| serde_json::from_value(v["recent"].clone()).ok())
        .unwrap_or_default()
}

impl Palette {
    pub fn new(dir: &Path, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Type a command or search..."));
        let sub = cx.subscribe_in(&input, window, |p, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => p.choose(p.picked, window, cx),
            InputEvent::Change => {
                p.picked = 0;
                p.rank(cx);
                cx.notify();
            }
            _ => {}
        });
        let path = dir.join(FILE);
        Self {
            open: false,
            picked: 0,
            commands: vec![],
            away: false,
            shown: vec![],
            recent: load(&path),
            path,
            input,
            scroll: ScrollHandle::new(),
            back: None,
            _sub: sub,
        }
    }

    pub fn show(&mut self, commands: Vec<Command>, away: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.commands = commands;
        self.away = away;
        self.open = true;
        self.picked = 0;
        self.back = window.focused(cx);
        self.input.update(cx, |i, cx| {
            i.set_value("", window, cx);
            i.focus(window, cx);
        });
        self.rank(cx);
        cx.notify();
    }

    fn rank(&mut self, cx: &App) {
        let query = self.input.read(cx).value();
        let query = query.trim();
        self.shown = rank_commands(&self.commands, query, &self.recent, MAX_ROWS);
        if !query.is_empty() {
            let mut last = vec![];
            if self.shown.is_empty() {
                let ask = format!("Ask Mordin about \u{201c}{query}\u{201d}");
                last.push(cmd(Kind::Ask, format!("{ASK}{query}"), ask, "sparkle"));
                let start = "New session with these words";
                last.push(cmd(Kind::Ask, format!("{START}{query}"), start, "edit"));
            }
            let now = crate::time::now_ms();
            let reads = parse_capture(query, None, &local(now)).reads(now).join(" · ");
            let add = format!("Add task: {query}");
            last.push(found(Kind::Add, format!("{ADD}{query}"), add, "add", reads));
            if self.away {
                let away = "Mordin does not answer. Try again";
                last.push(cmd(Kind::Away, "syncHub", away, "refresh"));
            }
            last.push(cmd(
                Kind::Everything,
                format!("{EVERYTHING}{query}"),
                "Show all results",
                "search",
            ));
            self.shown.extend(last.into_iter().map(|cmd| Row { cmd, hits: vec![] }));
        }
        self.scroll.scroll_to_item(0);
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.open) {
            return;
        }
        if let Some(back) = self.back.take() {
            back.focus(window, cx);
        }
        cx.emit(Closed);
        cx.notify();
    }

    fn choose(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.shown.get(i).cloned() else {
            return;
        };
        if row.cmd.kind < Kind::Ask {
            self.recent = remember(&self.recent, &row.cmd.id, MAX_ROWS);
            let _ = std::fs::write(&self.path, json!({ "recent": self.recent }).to_string());
        }
        self.close(window, cx);
        cx.emit(Run(row.cmd.id));
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.shown.len();
        match ev.keystroke.key.as_str() {
            "up" => self.picked = self.picked.saturating_sub(1),
            "down" => self.picked = (self.picked + 1).min(n.saturating_sub(1)),
            "escape" => self.close(window, cx),
            _ => return,
        }
        self.scroll.scroll_to_item(self.picked);
        cx.stop_propagation();
        cx.notify();
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        json!({
            "open": self.open,
            "query": self.input.read(cx).value().to_string(),
            "picked": self.picked,
            "rows": self.open.then(|| self.shown.iter().map(|r| &r.cmd.label).collect::<Vec<_>>()),
            "notes": self.open.then(|| self.shown.iter().map(|r| r.cmd.more.clone()).collect::<Vec<_>>()),
            "recent": self.recent,
        })
    }
}

// The words with the found letters bold.
fn marked(r: &Row) -> StyledText {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    let at = r.cmd.label.char_indices().enumerate();
    let ranges: Vec<_> = at
        .filter(|(i, _)| r.hits.contains(i))
        .map(|(_, (b, ch))| (b..b + ch.len_utf8(), bold))
        .collect();
    StyledText::new(r.cmd.label.clone()).with_highlights(ranges)
}

impl Palette {
    fn row_el(&self, i: usize, r: &Row, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let hover = c.list_hover;
        let mark = match r.cmd.state.filter(|s| *s != RowState::Later) {
            Some(state) => sign(state, c),
            None => kit::icon(r.cmd.icon, tokens::ICON, c.fg_muted),
        };
        // A session that asks says so in place of its project.
        let more = match r.cmd.state {
            Some(state @ (RowState::Needs | RowState::Failed)) => state.says().to_owned(),
            _ => r.cmd.more.clone(),
        };
        div()
            .id(("palette-row", i))
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_8)
            .h(tokens::H_LIST)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .text_color(c.fg_strong)
            .cursor_pointer()
            .when(i == self.picked, |d| kit::at(d, None, c))
            .when(i != self.picked, |d| d.hover(move |d| d.bg(hover)))
            .child(mark)
            .child(div().flex_1().min_w_0().truncate().child(marked(r)))
            .children((!more.is_empty()).then(|| kit::meta(more, c.fg_muted)))
            .children(r.cmd.key.map(|k| {
                let keys = k
                    .replace("Space", "␣")
                    .chars()
                    .map(|k| k.to_string())
                    .collect::<Vec<_>>();
                kit::meta(keys.join(" ").replace('␣', "Space"), c.fg_muted)
            }))
            .on_click(cx.listener(move |p, _, window, cx| p.choose(i, window, cx)))
    }
}

impl Render for Palette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let typed = !self.input.read(cx).value().trim().is_empty();
        let mut head = "";
        let mut rows = vec![];
        for (i, r) in self.shown.iter().enumerate() {
            let name = if r.cmd.kind == Kind::Chat && !typed {
                "Go on with"
            } else {
                r.cmd.kind.name()
            };
            let over = (name != head && !name.is_empty()).then(|| {
                div()
                    .px(tokens::SPACE_8)
                    .pt(tokens::SPACE_8)
                    .pb(tokens::SPACE_4)
                    .text_size(tokens::TEXT_META)
                    .text_color(c.fg_muted)
                    .child(name)
            });
            head = name;
            // One child for each row, so the picked one is scrolled to by its place.
            let row = self.row_el(i, r, &c, cx);
            rows.push(div().flex().flex_none().flex_col().children(over).child(row));
        }
        let clear = typed.then(|| {
            kit::icon_button("palette-clear", "Clear", "close", &c).on_click(cx.listener(|p, _, window, cx| {
                p.input.update(cx, |i, cx| i.set_value("", window, cx));
                p.rank(cx);
                cx.notify();
            }))
        });
        let field = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_4)
            .h(tokens::H_BAR)
            .px(tokens::SPACE_16)
            .border_b_1()
            .border_color(c.border)
            .child(kit::icon("search", tokens::ICON, c.fg_muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.input).appearance(false)),
            )
            .children(clear);
        div()
            .w(px(640.))
            .max_h(over_h(px(476.), window))
            .flex()
            .flex_col()
            .bg(c.surf_overlay)
            .border_1()
            .border_color(c.border_strong)
            .rounded(tokens::R_DIALOG)
            .shadow_lg()
            .text_size(tokens::TEXT_SMALL)
            .on_mouse_down_out(cx.listener(|p, _, window, cx| p.close(window, cx)))
            .capture_key_down(cx.listener(|p, ev, window, cx| p.key(ev, window, cx)))
            .child(field)
            .child(
                div()
                    .id("palette-rows")
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .px(tokens::SPACE_8)
                    .pb(tokens::SPACE_8)
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
    }
}
