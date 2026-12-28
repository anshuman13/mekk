// The panel at the right of an open file: its Outline, and the commits that changed it.
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{OpenFile, ShowCommit, fetch, outline};
use crate::net::{Api, GraphCommit, NetResult, has_language};
use crate::theme::kit::Tip as _;
use crate::theme::{Colors, Theme, kit, tokens};

const W: Pixels = px(300.);

#[derive(Clone, Copy)]
enum Part {
    Outline,
    Commits,
}

pub struct Side {
    api: Api,
    chat: String,
    path: Option<String>,
    // The panel shows. Only then its two parts are read.
    pub open: bool,
    folded: [bool; 2],
    symbols: Vec<outline::Symbol>,
    commits: Vec<GraphCommit>,
    // The file each part was read for, and why it could not be.
    loaded: [String; 2],
    failed: [Option<String>; 2],
}

impl EventEmitter<OpenFile> for Side {}
impl EventEmitter<ShowCommit> for Side {}

impl Side {
    pub fn new(api: Api, open: bool) -> Self {
        Self {
            api,
            chat: String::new(),
            path: None,
            open,
            folded: [false; 2],
            symbols: vec![],
            commits: vec![],
            loaded: Default::default(),
            failed: Default::default(),
        }
    }

    pub fn set_chat(&mut self, chat: &str, cx: &mut Context<Self>) {
        self.chat = chat.to_owned();
        self.path = None;
        self.refresh(cx);
    }

    pub fn show(&mut self, path: Option<String>, cx: &mut Context<Self>) {
        if self.path != path {
            self.path = path;
            self.load(cx);
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        self.open = !self.open;
        self.load(cx);
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.loaded = Default::default();
        self.load(cx);
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(path) = self.path.clone().filter(|_| self.open && !self.chat.is_empty()) else {
            return;
        };
        if self.loaded[0] != path {
            self.symbols.clear();
            self.loaded[0].clone_from(&path);
            let (api, chat, p, at) = (self.api.clone(), self.chat.clone(), path.clone(), path.clone());
            fetch(
                cx,
                move || symbols(&api, &chat, &p),
                move |s, symbols, cx| {
                    if s.loaded[0] == at {
                        (s.symbols, s.failed[0]) = or_why(symbols);
                        cx.notify();
                    }
                },
            );
        }
        if self.loaded[1] != path {
            self.commits.clear();
            self.loaded[1].clone_from(&path);
            let (api, chat, p) = (self.api.clone(), self.chat.clone(), path.clone());
            fetch(
                cx,
                move || api.file_log(&chat, &p, 50).map(|g| g.commits),
                move |s, commits, cx| {
                    if s.loaded[1] == path {
                        (s.commits, s.failed[1]) = or_why(commits);
                        cx.notify();
                    }
                },
            );
        }
    }

    fn card(&self, part: Part, rows: Vec<AnyElement>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let at = part as usize;
        let (label, what, none) = match part {
            Part::Outline => ("Outline", "outline", "No symbols"),
            Part::Commits => ("Commits", "commits", "No commits"),
        };
        let folded = self.folded[at];
        let arrow = if folded { "fold-shut" } else { "fold-open" };
        let head = div()
            .id(label)
            .role(Role::Button)
            .aria_label(label)
            .aria_expanded(!folded)
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_6)
            .h(tokens::H_LIST)
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.fg_muted)
            .cursor_pointer()
            .child(label)
            .child(kit::icon(arrow, tokens::ICON_SMALL, c.fg_muted))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.folded[at] = !s.folded[at];
                cx.notify();
            }));
        let failed = self.failed[at].clone().map(|why| {
            let retry = kit::button(("side-retry", at), "Retry", c).on_click(cx.listener(move |s, _, _, cx| {
                s.loaded[at].clear();
                s.load(cx);
            }));
            crate::theme::failed(cx, format!("Could not load the {what}: {why}"), Some(retry), c)
        });
        let empty = (rows.is_empty() && failed.is_none()).then(|| div().text_color(c.fg_muted).child(none));
        let body = div()
            .id((label, 1usize))
            .flex()
            .flex_col()
            .min_h_0()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .pb(tokens::SPACE_4)
            .children(failed)
            .children(empty)
            .children(rows);
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .px(tokens::SPACE_12)
            .py(tokens::SPACE_6)
            .rounded(tokens::R_CONTROL)
            .border_1()
            .border_color(c.border)
            .bg(c.background_lane_card)
            .child(head)
            .children((!folded).then_some(body))
    }

    fn row(id: impl Into<ElementId>, icon: &str, text: String, c: &Colors) -> Stateful<Div> {
        let hover = c.list_hover;
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_8)
            .h(tokens::H_CONTROL)
            .mx(-tokens::SPACE_8)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(kit::icon(icon, tokens::ICON, c.fg_muted).flex_none())
            .child(kit::cut(text).flex_1().min_w_0())
    }
}

impl Render for Side {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let path = self.path.clone().unwrap_or_default();
        let symbols = self.symbols.iter().enumerate().map(|(i, s)| {
            let (path, line) = (path.clone(), s.line);
            Self::row(("sym", i), s.icon, s.name.clone(), &c)
                .pl(tokens::SPACE_8 + tokens::SPACE_12 * s.depth as f32)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(OpenFile {
                        path: path.clone(),
                        line: Some(line),
                    })
                }))
                .into_any_element()
        });
        let symbols = symbols.collect();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0., |d| d.as_millis() as f64);
        let commits = self.commits.iter().enumerate().map(|(i, cm)| {
            let (path, commit) = (path.clone(), cm.clone());
            Self::row(("commit", i), "git-commit", cm.subject.clone(), &c)
                .child(kit::meta(ago(now - cm.at), c.fg_muted))
                .tip(format!("{}, {}", cm.author, cm.subject))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(ShowCommit {
                        commit: commit.clone(),
                        path: path.clone(),
                    })
                }))
                .into_any_element()
        });
        let commits = commits.collect();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(W)
            .h_full()
            .gap(tokens::SPACE_8)
            .p(tokens::SPACE_8)
            .text_size(tokens::TEXT_SMALL)
            .child(self.card(Part::Outline, symbols, &c, cx))
            .child(self.card(Part::Commits, commits, &c, cx))
    }
}

fn symbols(api: &Api, chat: &str, path: &str) -> NetResult<Vec<outline::Symbol>> {
    let file = api.read_file(chat, path)?;
    if outline::has_markdown(path) {
        return Ok(outline::markdown(&file.content));
    }
    if has_language(path)
        && let Ok(r) = api.ts(chat, path, &file.content, "navtree", 0)
    {
        let symbol = |s: crate::net::TsSymbol| outline::Symbol {
            icon: outline::kind_icon(&s.kind),
            name: s.name,
            line: s.line,
            depth: s.depth,
        };
        return Ok(r.symbols.unwrap_or_default().into_iter().map(symbol).collect());
    }
    Ok(outline::scan(&file.content))
}

// What loaded, or nothing and why.
fn or_why<T>(r: NetResult<Vec<T>>) -> (Vec<T>, Option<String>) {
    match r {
        Ok(rows) => (rows, None),
        Err(e) => (vec![], Some(e.to_string())),
    }
}

// "now", "5m", "3h", "2d", "4w", "8mo" since a time in ms.
fn ago(ms: f64) -> String {
    let m = (ms / 60_000.).max(0.) as u64;
    match m {
        0 => "now".into(),
        1..=59 => format!("{m}m"),
        60..=1439 => format!("{}h", m / 60),
        1440..=20159 => format!("{}d", m / 1440),
        20160..=86399 => format!("{}w", m / 10080),
        _ => format!("{}mo", m / 43200),
    }
}
