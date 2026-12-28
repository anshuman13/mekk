// How the list of the Library draws: the tabs with the search and the display options, then the pages that changed last,
// all pages by their section, and what the display options add: facts that may be old, and pages that were put away.
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};
use tilework_gpui::{Button, Choices, GroupHeader};

use super::acts::entry;
use super::forms::Form;
use super::rules::{self, PageLine, page_of, page_title};
use super::{View, Wiki};
use crate::format::plural;
use crate::hub::look;
use crate::hub::meetings::rules::Decision;
use crate::hub::pair::search_row;
use crate::hub::rows::{key, meeting_title};
use crate::hub::tasks::search::match_hits;
use crate::theme::Colors;
use crate::theme::menu;
use crate::theme::press::{on, pill, press};
use crate::theme::{Theme, kit, tokens};
use crate::time::{now_ms, when};
use crate::workspace::editor::gutter::age;
use crate::workspace::files::char_ranges;

// The pages under Changed last.
const RECENT: usize = 5;
// How much of a row what stands at its end may take.
const END: f32 = 0.6;

// "2d", or nothing without a time.
pub fn ago(at: i64) -> String {
    if at > 0 {
        age(at as f64, now_ms() as f64)
    } else {
        String::new()
    }
}

fn lit(t: &str, query: &str, c: &Colors) -> StyledText {
    let hits = if query.is_empty() {
        Vec::new()
    } else {
        match_hits(t, query)
    };
    StyledText::new(t.to_string()).with_highlights(char_ranges(t, &hits, c.accent))
}

pub fn section_icon(name: &str) -> &'static str {
    match name {
        "Projects" => "cube",
        "Teams" | "People" => "person",
        "Practices" => "book",
        _ => "file",
    }
}

// The groups that are no section.
const LAST: &str = "Changed last";
const OLD: &str = "May be old";
const CHANGED: &str = "A later decision may have changed them";
const AWAY: &str = "Put away";
const FACTS: &str = "Facts";
const FOUND: &str = "Pages";

#[derive(Clone, Copy)]
enum Item {
    Overview,
    // A group: its icon and how many rows it has.
    Head(&'static str, usize),
    // A row of `Changed last`, of all pages by their change, and of a section.
    Recent(usize),
    Changed(usize),
    Page(usize, usize),
    Stale(usize),
    Drift(usize),
    Away(usize),
    HitFact(usize),
    HitPage(usize),
    Loading,
    NoHits,
    End,
}

// What the list shows of all pages and facts, computed once per change of the rows.
pub struct Library {
    overview: Option<Row>,
    sections: Vec<(String, Vec<Row>)>,
    // By page key.
    pub lines: HashMap<String, PageLine>,
    recent: Vec<Row>,
    changed: Vec<Row>,
    archived: Vec<Row>,
    stale: Vec<Row>,
    drift: Vec<(Row, Decision)>,
}

pub struct Hits {
    pages: Vec<Row>,
    claims: Vec<Row>,
}

// The facts to confirm here. The memories among them are on the Memory page.
pub fn stale_on_pages(facts: &[Row], pages: &[Row], meetings: &[Row], now: i64) -> Vec<Row> {
    let mut out = rules::stale_facts(facts, pages, meetings, now);
    out.retain(|f| page_of(f).is_some());
    out
}

fn row(id: String, c: &Colors) -> Stateful<Div> {
    look::line(SharedString::from(id), c).cursor_pointer()
}

// What stands at the end of a row: words that are cut, and a time in its own column.
fn ends(words: String, time: String, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(tokens::SPACE_12)
        .min_w_0()
        .max_w(relative(END))
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(kit::cut(words).min_w_0())
        .child(div().flex_none().min_w(px(28.)).flex().justify_end().child(time))
}

impl Wiki {
    pub fn library(&self, cx: &App) -> Rc<Library> {
        self.library.get(self.hub.read(cx).stamp(), || {
            let (pages, facts, meetings) = (
                self.rows("pages", cx),
                self.rows("facts", cx),
                self.rows("meetings", cx),
            );
            let now = now_ms();
            let lines = rules::page_lines(pages, facts);
            Library {
                recent: rules::recent_pages(pages, &lines, RECENT),
                changed: rules::changed_pages(pages, &lines),
                lines,
                overview: rules::overview(pages),
                sections: rules::sections(pages),
                archived: rules::archived_pages(pages),
                stale: stale_on_pages(facts, pages, meetings, now),
                drift: rules::drift_facts(facts, pages, meetings, now, 90),
            }
        })
    }

    // Pages and To approve, over both of them.
    pub fn tabs_el(&self, cx: &Context<Self>) -> Choices {
        let me = cx.weak_entity();
        let at = usize::from(self.view == View::Review);
        Choices::pills("wiki-tabs", "Library", ["Pages", "To approve"], Some(at)).on_pick(move |i, window, cx| {
            let to = if *i == 1 { View::Review } else { View::Index };
            let _ = me.update(cx, |w, cx| w.go(to, window, cx));
        })
    }

    fn display_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let me = cx.weak_entity();
        let toggle = |label: &'static str, on: bool, act: fn(&mut Self)| {
            let me = me.clone();
            menu::Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |w, cx| {
                    act(w);
                    w.list.top();
                    cx.notify();
                });
            })
        };
        let entries = vec![
            toggle("By kind", !self.by_change, |w| w.by_change = false),
            toggle("By last change", self.by_change, |w| w.by_change = true),
            toggle("Show what may be old", self.show_old, |w| w.show_old = !w.show_old).apart(),
            toggle("Show put away pages", self.show_away, |w| w.show_away = !w.show_away),
            entry("Ask the Library", "sparkle", cx, |w, window, cx| {
                w.start(Form::Ask, window, cx);
            })
            .apart(),
        ];
        menu::icon("wiki-display", "sliders", "Display options", entries.into())
    }

    // A fact with the page it is on.
    fn fact_row(
        &self,
        id: &str,
        f: &Row,
        words: impl IntoElement,
        end: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        let fact = f.clone();
        row(format!("{id}-{}", key(f)), &c)
            .child(kit::icon("note", tokens::ICON_ROW, c.fg_muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(words),
            )
            .child(ends(end, ago(num(f, "at")), &c))
            .on_click(cx.listener(move |w, _, window, cx| w.open_claim(&fact, window, cx)))
    }

    fn hit_fact(&self, f: &Row, plain: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        let place = match page_of(f) {
            Some(_) => self.claim_page(f, cx),
            None => "Memory".into(),
        };
        let place = if super::state(f) == Some("retired") {
            format!("{place}, before")
        } else {
            place
        };
        self.fact_row("claim-hit", f, lit(text(f, "text"), plain, &c), place, cx)
    }

    // A page and the newest thing it says. `plain` is what a search looks for, which the title marks.
    fn page_row(&self, p: &Row, list: &str, plain: &str, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let lib = self.library(cx);
        let line = lib.lines.get(&key(p));
        let about = line.and_then(|l| l.newest.clone());
        let about = about.unwrap_or_else(|| rules::one_line(text(p, "summary")));
        let changed = line.map_or(0, |l| l.changed);
        let (id, gone) = (text(p, "id").to_string(), p.clone());
        let k = format!("{list}-{}", key(p));
        let el = row(k.clone(), &c)
            .child(kit::icon("file", tokens::ICON_ROW, c.fg_strong))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(lit(&page_title(p), plain, &c)),
            )
            .child(ends(about, ago(changed), &c))
            .on_click(cx.listener(move |w, _, window, cx| w.open(&id, window, cx)));
        let away = entry("Put away", "archive", cx, move |w, window, cx| {
            w.archive(&gone, window, cx)
        });
        menu::on_right_click(&k, el, Rc::new(vec![away]))
    }

    fn away_row(&self, p: &Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        let (back, id) = (p.clone(), text(p, "id").to_owned());
        row(format!("archived-{}", key(p)), &c)
            .child(kit::icon("file", tokens::ICON_ROW, c.fg_muted))
            .child(look::name(page_title(p), &c).text_color(c.fg_muted))
            .child(look::fact(ago(num(p, "updated_at")), c.fg_muted))
            .child(press(
                format!("restore-{}", key(p)),
                "Restore",
                pill,
                false,
                cx,
                move |w, _, cx| w.restore(&back, cx),
            ))
            .on_click(cx.listener(move |w, _, window, cx| w.open(&id, window, cx)))
    }

    pub fn claim_page(&self, f: &Row, cx: &App) -> String {
        self.rows("pages", cx)
            .iter()
            .find(|p| Some(text(p, "id")) == page_of(f) && text(p, "profile") == text(f, "profile"))
            .map_or_else(|| "Page not found".into(), page_title)
    }

    fn stale_row(&self, f: &Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let used = num(f, "used_count");
        let used = if used > 0 {
            format!(", used on {}", plural(used as usize, "day"))
        } else {
            String::new()
        };
        let end = format!("{}{used}", self.claim_page(f, cx));
        let still = f.clone();
        self.fact_row("stale", f, text(f, "text").to_owned(), end, cx)
            .child(press(
                format!("confirm-{}", key(f)),
                "Still true",
                pill,
                false,
                cx,
                move |w, _, cx| w.act(cx, |d, cx| d.confirm(&still, cx)),
            ))
    }

    fn drift_row(&self, f: &Row, d: &Decision, cx: &mut Context<Self>) -> Stateful<Div> {
        let end = format!(
            "{}, {}: {}",
            meeting_title(&d.meeting),
            when(d.at, now_ms()),
            rules::one_line(&d.text)
        );
        self.fact_row("drift", f, text(f, "text").to_owned(), end, cx)
    }

    fn group_head(&self, name: &str, icon: &'static str, n: usize, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let k = name.to_owned();
        let fold = on(cx, move |w: &mut Self, _, cx| {
            if !w.folded.remove(&k) {
                w.folded.insert(k.clone());
            }
            cx.notify();
        });
        let head = GroupHeader::new(format!("wiki-{name}"), name.to_owned())
            .mark(icon, c.fg_muted)
            .count(n)
            .on_fold(!self.folded.contains(name), move |_, window, cx| fold(window, cx));
        div().px(tokens::SPACE_8).pb(tokens::SPACE_2).child(head)
    }

    // The rows of the list with their keys. The name of a group is the key of its head.
    fn items(&self, lib: &Library, hits: Option<&Hits>, cx: &App) -> Vec<(Item, String)> {
        let mut out: Vec<(Item, String)> = Vec::new();
        let mut group = |name: &str, icon: &'static str, rows: Vec<(Item, String)>| {
            if rows.is_empty() {
                return;
            }
            out.push((Item::Head(icon, rows.len()), name.to_owned()));
            if !self.folded.contains(name) {
                out.extend(rows);
            }
        };
        fn keyed<'a>(
            name: &str,
            rows: impl Iterator<Item = &'a Row>,
            item: impl Fn(usize) -> Item,
        ) -> Vec<(Item, String)> {
            rows.enumerate()
                .map(|(i, r)| (item(i), format!("{name}:{}", key(r))))
                .collect()
        }
        if let Some(hits) = hits {
            group(FACTS, "note", keyed("fact", hits.claims.iter(), Item::HitFact));
            group(FOUND, "file", keyed("hit", hits.pages.iter(), Item::HitPage));
            if out.is_empty() {
                out.push((Item::NoHits, "none".into()));
            }
            return out;
        }
        if self.by_change {
            group(LAST, "history", keyed("changed", lib.changed.iter(), Item::Changed));
        } else {
            group(LAST, "history", keyed("recent", lib.recent.iter(), Item::Recent));
            for (s, (name, pages)) in lib.sections.iter().enumerate() {
                group(
                    name,
                    section_icon(name),
                    keyed("page", pages.iter(), |i| Item::Page(s, i)),
                );
            }
        }
        if self.show_old {
            group(OLD, "history", keyed("stale", lib.stale.iter(), Item::Stale));
            let drift = lib.drift.iter().map(|(f, _)| f);
            group(CHANGED, "warning", keyed("drift", drift, Item::Drift));
        }
        if self.show_away {
            group(AWAY, "archive", keyed("away", lib.archived.iter(), Item::Away));
        }
        if lib.overview.is_some() {
            out.insert(0, (Item::Overview, "overview".into()));
        }
        if !self.hub.read(cx).tables.contains_key("pages") {
            out.push((Item::Loading, "loading".into()));
        }
        out
    }

    fn list_el(&self, lib: Rc<Library>, cx: &mut Context<Self>) -> AnyElement {
        let q = self.query(cx);
        let plain = q.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        let hits = (!q.is_empty()).then(|| {
            self.hits.get((self.hub.read(cx).rev, q.clone()), || {
                let (pages, claims) = rules::search_wiki(self.rows("pages", cx), self.rows("facts", cx), &q);
                Hits {
                    pages: pages.into_iter().cloned().collect(),
                    claims: claims.into_iter().cloned().collect(),
                }
            })
        });
        let mut items = self.items(&lib, hits.as_deref(), cx);
        items.push((Item::End, "end".into()));
        self.list
            .set(items.iter().map(|(_, k)| (k.clone(), None)).collect(), None);
        let draw = move |w: &mut Self, i: usize, _: &mut Window, cx: &mut Context<Self>| {
            let c = Theme::of(cx).c;
            let stop = |el: Stateful<Div>, cx: &App| kit::stop(el, &c, cx).into_any_element();
            let hit = hits.as_deref();
            let el = match &items[i] {
                (Item::Overview, _) => match &lib.overview {
                    Some(o) => w.page_row(o, "overview", "", cx),
                    None => div().into_any_element(),
                },
                (Item::Head(icon, n), name) => w.group_head(name, icon, *n, cx).into_any_element(),
                (Item::Recent(i), _) => w.page_row(&lib.recent[*i], "recent", "", cx),
                (Item::Changed(i), _) => w.page_row(&lib.changed[*i], "changed", "", cx),
                (Item::Page(s, i), _) => w.page_row(&lib.sections[*s].1[*i], "page", "", cx),
                (Item::Stale(i), _) => stop(w.stale_row(&lib.stale[*i], cx), cx),
                (Item::Drift(i), _) => {
                    let (f, d) = &lib.drift[*i];
                    stop(w.drift_row(f, d, cx), cx)
                }
                (Item::Away(i), _) => stop(w.away_row(&lib.archived[*i], cx), cx),
                (Item::HitFact(i), _) => match hit.and_then(|h| h.claims.get(*i)) {
                    Some(f) => stop(w.hit_fact(f, &plain, cx), cx),
                    None => div().into_any_element(),
                },
                (Item::HitPage(i), _) => match hit.and_then(|h| h.pages.get(*i)) {
                    Some(p) => w.page_row(p, "hit", &plain, cx),
                    None => div().into_any_element(),
                },
                (Item::Loading, _) => div()
                    .px(tokens::SPACE_16)
                    .child(kit::loading_lines("wiki-loading", 5))
                    .into_any_element(),
                (Item::NoHits, _) => div()
                    .p(tokens::SPACE_16)
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(c.fg_muted)
                    .child(format!("Nothing in the Library matches “{q}”"))
                    .into_any_element(),
                (Item::End, _) => div().h(tokens::SPACE_24).into_any_element(),
            };
            div().child(el).into_any_element()
        };
        self.list.view(cx.processor(draw)).into_any_element()
    }

    pub fn index_el(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let lib = self.library(cx);
        let new = on(cx, |w: &mut Self, window, cx| w.start(Form::Page, window, cx));
        let head = look::head("book", "Library", &c).child(
            Button::new("wiki-new-page", "New page")
                .icon("add")
                .round()
                .on_click(move |_, window, cx| new(window, cx)),
        );
        let hub = self.hub.read(cx);
        let empty = lib.sections.is_empty() && lib.archived.is_empty() && hub.tables.contains_key("pages");
        if empty && self.query(cx).is_empty() && !hub.unread() {
            let new = press(
                "wiki-first-page",
                "New page",
                Button::primary,
                false,
                cx,
                |w: &mut Self, window, cx| {
                    w.start(Form::Page, window, cx);
                },
            );
            return look::page()
                .child(head)
                .child(look::bar_row().child(self.tabs_el(cx)))
                .child(look::nothing(
                    "book",
                    "Nothing in the Library yet",
                    "What you decide in meetings and Slack collects here, once you have said yes to it.",
                    [new],
                    &c,
                ))
                .into_any_element();
        }
        let bar = look::bar_row()
            .child(self.tabs_el(cx))
            .child(div().flex_1())
            .child(look::round(
                "wiki-find",
                "search",
                "Search the Library",
                cx,
                |w: &mut Self, window, cx| {
                    if w.finding {
                        w.close_search(window, cx);
                    } else {
                        w.find(window, cx);
                    }
                },
            ))
            .child(self.display_menu(cx));
        let search = self
            .finding
            .then(|| search_row("wiki-find-close", &self.search, &c, cx, Self::close_search));
        look::page()
            .child(head)
            .child(bar)
            .children(look::not_synced(&self.hub, "The Library", &c, cx))
            .children(search)
            .child(div().flex_1().min_h_0().child(self.list_el(lib, cx)))
            .into_any_element()
    }
}
