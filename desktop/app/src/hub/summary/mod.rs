// The Slack page: what was decided, what was said to all and what nobody answered, today or this week, with the chats
// Mordin read in the side column, and what went out for you while you are away. Read again asks the hub for a new brief.
mod away;
mod read;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};
use serde_json::{Value, json};
use tilework_gpui::Choices;

use super::home::{Go, is_slack_ask};
use super::setup::Setup;
use super::{Hub, look};
use crate::page_text::PageText;
use crate::shell::history::{Spot, Top};
use crate::shell::wake::{self, Reads, Scope};
use crate::sidebar::Page;
use crate::theme::press::{pill, press};
use crate::theme::{Colors, Theme, keys, kit, tokens};
use crate::time::{clock, day_long, now_ms, stamp};
use away::Away;
use read::{Line, briefs_since, chats_since, sections, since};

const LOADING: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Today,
    Week,
    Sent,
}

impl Tab {
    const EACH: [(Self, &'static str); 3] = [
        (Self::Today, "Today"),
        (Self::Week, "This week"),
        (Self::Sent, "Sent for you"),
    ];
}

pub struct Summary {
    hub: Entity<Hub>,
    setup: Entity<Setup>,
    pub focus: FocusHandle,
    tab: Tab,
    busy: bool,
    away: Away,
    note: Option<String>,
    // The width the page has, set by the shell.
    pub room: Pixels,
    scroll: ScrollHandle,
    _subs: [Subscription; 2],
    _reads: Entity<Reads>,
}

impl EventEmitter<Go> for Summary {}

// The line under a page's title.
fn under(says: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .pt(tokens::SPACE_4)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(says.into())
}

impl Summary {
    pub fn new(hub: Entity<Hub>, setup: Entity<Setup>, cx: &mut Context<Self>) -> Self {
        Self {
            _subs: [
                cx.observe(&hub, |_, _, cx| cx.notify()),
                cx.observe(&setup, |_, _, cx| cx.notify()),
            ],
            _reads: wake::reads(Scope::Page(Page::Summary), cx, Self::read_away),
            hub,
            setup,
            focus: cx.focus_handle(),
            tab: Tab::Today,
            busy: false,
            away: Away::default(),
            note: None,
            room: px(1200.),
            scroll: ScrollHandle::new(),
        }
    }

    fn show(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        Top::default().put(&self.scroll);
        cx.notify();
    }

    fn chats(&self, cx: &App) -> Vec<Row> {
        chats_since(self.hub.read(cx).rows("chats"), since(self.tab == Tab::Week, now_ms()))
    }

    fn briefs(&self, cx: &App) -> Vec<Row> {
        briefs_since(self.hub.read(cx).rows("briefs"), since(self.tab == Tab::Week, now_ms()))
    }

    fn sections(&self, briefs: &[Row], cx: &App) -> Vec<(String, Vec<Line>)> {
        let chats = self.hub.read(cx).rows("chats").iter();
        let chats: Vec<(String, String, bool)> = chats
            .map(|r| {
                (
                    text(r, "url").to_owned(),
                    text(r, "name").to_owned(),
                    text(r, "kind") == "channel",
                )
            })
            .collect();
        sections(briefs, &chats)
    }

    fn read_again(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        self.note = None;
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.hub_summarize_slack() }).await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                s.note = Some(match got {
                    Ok(0) => "Mordin read Slack again".to_owned(),
                    Ok(1) => "Mordin read Slack again and found 1 task".to_owned(),
                    Ok(n) => format!("Mordin read Slack again and found {n} tasks"),
                    Err(e) => format!("Slack was not read: {e}"),
                });
                s.hub.update(cx, |h, cx| h.sync(cx));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn place(&self) -> Spot {
        Spot::new(&[], Top::of(&self.scroll))
    }

    pub fn go_to(&mut self, spot: &Spot, _: &mut Window, cx: &mut Context<Self>) -> bool {
        spot.top.put(&self.scroll);
        cx.notify();
        true
    }

    // What a chat reads of it.
    pub fn page_text(&self, cx: &App) -> PageText {
        let mut page = PageText::new("Slack");
        for (name, lines) in self.sections(&self.briefs(cx), cx) {
            let line = |l: Line| [l.text, l.who, l.url.unwrap_or_default()].join(" | ");
            page = page.list(&name, lines.into_iter().map(line));
        }
        let chat = |r: &Row| [text(r, "name"), text(r, "summary"), text(r, "url")].join(" | ");
        page.list("Chats read", self.chats(cx).iter().map(chat))
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let sections = self.sections(&self.briefs(cx), cx);
        json!({
            "tab": format!("{:?}", self.tab).to_lowercase(),
            "brief": sections.iter().map(|(name, lines)| json!({ "name": name, "lines": lines.len() })).collect::<Vec<_>>(),
            "chats": self.chats(cx).len(),
            "away": self.away.is_set(),
            "busy": self.busy,
            "note": self.note,
        })
    }

    fn waiting(&self, cx: &App) -> usize {
        let items = self.hub.read(cx).rows("items").iter();
        items.filter(|r| is_slack_ask(r)).count()
    }

    fn side_el(&self, narrow: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let n = self.waiting(cx);
        let waits = (n > 0).then(|| {
            let icon = kit::icon("inbox", tokens::ICON, c.fg_muted);
            let row = look::side_row("slack-waits", icon, format!("{n} in Needs you"), true, c)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Go(Page::Needs))));
            look::side_group("Waits for you", [row.into_any_element()], c)
        });
        let now = now_ms();
        let chats = self.chats(cx).into_iter().map(|r| {
            let name = Some(text(&r, "name"))
                .filter(|n| !n.is_empty())
                .unwrap_or("Untitled")
                .to_owned();
            let dm = text(&r, "kind") == "dm";
            let icon = if dm {
                look::face(&name).into_any_element()
            } else {
                kit::icon("comment", tokens::ICON, c.fg_muted).into_any_element()
            };
            let label = if text(&r, "kind") == "channel" {
                format!("#{}", name.trim_start_matches('#'))
            } else {
                name
            };
            let url = text(&r, "url").to_owned();
            let row = look::side_row(
                SharedString::from(format!("slack-{}", text(&r, "id"))),
                icon,
                label,
                true,
                c,
            );
            row.child(look::fact(stamp(num(&r, "last_at"), now), c.fg_muted))
                .on_click(move |_, _, cx| {
                    if url.starts_with("https://") || url.starts_with("http://") {
                        cx.open_url(&url);
                    }
                })
                .into_any_element()
        });
        let chats: Vec<AnyElement> = chats.collect();
        let away = self.away_rows(c, cx);
        look::side(narrow)
            .children(waits)
            .children((!chats.is_empty()).then(|| look::side_group("Chats read", chats, c)))
            .children((!away.is_empty()).then(|| look::side_group("While you are away", away, c)))
    }

    fn lines_el(&self, briefs: &[Row], c: &Colors, cx: &App) -> Div {
        let now = now_ms();
        let (title, says) = if self.tab == Tab::Week {
            ("Slack this week", format!("Since {}", day_long(since(true, now), now)))
        } else {
            let read = briefs.first().map(|b| format!("Read at {}", clock(num(b, "to_at"))));
            ("Slack today", read.unwrap_or_default())
        };
        let mut out = div().child(look::title(title, c)).child(under(says, c));
        for (i, (name, lines)) in self.sections(briefs, cx).into_iter().enumerate() {
            out = out.child(look::sect(name, "", c));
            for (j, l) in lines.into_iter().enumerate() {
                let at = l.at.map(|at| stamp(at, now)).unwrap_or_default();
                let row = look::tall(SharedString::from(format!("slack-line-{i}-{j}")), c)
                    .child(look::two(l.text, l.who, c))
                    .child(look::fact(at, c.fg_muted));
                out = out.child(match l.url {
                    Some(url) => row
                        .cursor_pointer()
                        .on_click(move |_, _, cx| cx.open_url(&url))
                        .into_any_element(),
                    None => row.into_any_element(),
                });
            }
        }
        out
    }

    // Slack is signed out: since when, and the way back in.
    fn broken_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let row = self
            .setup
            .read(cx)
            .rows()
            .iter()
            .find(|r| r.id.starts_with("scan:slack"))?
            .clone();
        let scans = &self.hub.read(cx).scans;
        let ok = scans
            .iter()
            .find(|s| s["scan"].as_str().is_some_and(|n| n.starts_with("slack")));
        let since = ok
            .and_then(|s| s["ok"].as_i64())
            .map(|at| format!(" It was last read at {}.", stamp(at, now_ms())));
        let head = row
            .text
            .split(": ")
            .next()
            .unwrap_or(&row.text)
            .trim_end_matches('.')
            .to_owned();
        let words = format!("{head}.{} New messages do not come in.", since.unwrap_or_default());
        let act = self.setup.update(cx, |s, cx| s.act_quiet(&row, c, cx));
        let line = kit::notice(c)
            .child(kit::icon("warning", tokens::ICON, c.warn))
            .child(div().flex_1().min_w_0().text_color(c.fg_strong).child(words))
            .child(act);
        Some(div().flex_none().px(tokens::SPACE_8).pt(tokens::SPACE_8).child(line))
    }

    fn head_el(&self, briefs: &[Row], c: &Colors, cx: &mut Context<Self>) -> Div {
        let full = briefs
            .iter()
            .map(|b| text(b, "text").to_owned())
            .collect::<Vec<_>>()
            .join("\n\n");
        let copy = (!full.is_empty()).then(|| {
            look::quiet("sm-copy", "copy", "Copy as text", cx, move |s, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(full.clone()));
                s.note = Some("Copied".into());
                cx.notify();
            })
        });
        let label = if self.busy { "Reading Slack" } else { "Read again" };
        let again = (!self.hub.read(cx).not_connected("slack"))
            .then(|| press("sm-summarize", label, pill, self.busy, cx, |s, _, cx| s.read_again(cx)));
        look::head("comment", "Slack", c).children(copy).children(again)
    }

    fn tabs_el(&self, cx: &mut Context<Self>) -> Div {
        let me = cx.weak_entity();
        let at = Tab::EACH.iter().position(|t| t.0 == self.tab);
        let tabs = Choices::pills("slack-tabs", "Slack", Tab::EACH.map(|t| t.1), at).on_pick(move |i, _, cx| {
            let tab = Tab::EACH[*i].0;
            let _ = me.update(cx, |s, cx| s.show(tab, cx));
        });
        look::bar_row().child(tabs)
    }

    fn note_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let close = kit::icon_button("sm-note-close", "Close", "close", c).on_click(cx.listener(|s, _, _, cx| {
            s.note = None;
            cx.notify();
        }));
        Some(kit::note(self.note.clone()?, c.fg_strong, vec![close], c))
    }
}

impl Render for Summary {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let briefs = self.briefs(cx);
        let hub = self.hub.read(cx);
        let (reading, off) = (!hub.tables.contains_key("chats"), hub.not_connected("slack"));
        let quiet = self.sections(&briefs, cx).is_empty();
        let narrow = self.room < look::NARROW;
        let body = if reading {
            div()
                .px(tokens::SPACE_48)
                .child(kit::loading_lines("sm-loading", LOADING))
        } else if off {
            let words = "Mordin then shows what people ask you there, and sums up each channel.";
            super::connect_state("comment-discussion", "Slack is not connected", words, &c)
        } else {
            let main = match self.tab {
                Tab::Sent => self.sent_el(&c, cx),
                _ if quiet => {
                    let words = "Nobody wrote anything that matters to you. Mordin reads Slack every 15 minutes on weekdays from 07 to 19.";
                    let head = if self.tab == Tab::Week {
                        "A quiet week"
                    } else {
                        "A quiet day"
                    };
                    div().child(look::title(head, &c)).child(under(words, &c))
                }
                _ => self.lines_el(&briefs, &c, cx),
            };
            div()
                .flex()
                .when(narrow, |d| d.flex_col())
                .gap(tokens::SPACE_48)
                .max_w(look::TEXT_W + px(348.) + tokens::SPACE_48)
                .mx_auto()
                .px(tokens::SPACE_48)
                .pt(tokens::SPACE_12)
                .pb(tokens::SPACE_48)
                .child(main.flex_1().min_w_0().max_w(look::TEXT_W))
                .child(self.side_el(narrow, &c, cx))
        };
        let head = self.head_el(&briefs, &c, cx);
        let page = look::page()
            .child(head)
            .children(look::not_synced(&self.hub, "This page", &c, cx))
            .children(self.broken_el(&c, cx))
            .child(self.tabs_el(cx))
            .child(
                div()
                    .id("summary-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(body),
            );
        let note = self.note_el(&c, cx);
        let window = self.away_window(cx);
        keys::over(div().id("summary"), "Summary", Some(&self.scroll))
            .track_focus(&self.focus)
            .size_full()
            .child(kit::noted(page, note))
            .children(window)
    }
}
