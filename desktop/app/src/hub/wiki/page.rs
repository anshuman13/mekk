// How a page of the Library draws: its title, what waits for a yes, the facts by heading, what was true before, and in
// the side column what it is, where it comes from and where it is used.
use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};
use tilework_gpui::{Breadcrumbs, Button};

use super::acts::{REASONS, Way, entry, said, said_line};
use super::approve::Question;
use super::claims::state;
use super::forms::Form;
use super::index::{ago, section_icon};
use super::rules::{self, ANY_AGE, Claim, Group, Mention, Mentions, PAGES, page_of, page_title};
use super::{View, Wiki};
use crate::hub::look;
use crate::hub::pair::{opens, pill_menu, quiet};
use crate::hub::rows::key;
use crate::hub::search::Open;
use crate::hub::search::rules::Kind;
use crate::pane;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{day, now_ms};

// How many rows the side column and Before start with.
const FEW: usize = 6;

// What a page shows of all facts, computed once per change of the rows.
pub struct PageData {
    groups: Vec<Group>,
    before: Vec<(Row, i64)>,
    pending: Vec<Row>,
    // The places the facts come from, the newest first.
    from: Vec<Place>,
    mentions: Mentions,
}

#[derive(Clone, Copy)]
enum Item {
    Title,
    Pending(usize),
    Heading(usize),
    Claim(usize, usize),
    BeforeHead,
    Before(usize),
    More,
    Empty,
    // The side column, where it has no room beside the page.
    Side,
    End,
}

struct Place {
    label: String,
    at: i64,
    // A fact of it, for the way there.
    fact: Row,
    n: usize,
}

fn places(groups: &[Group]) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    for f in groups.iter().flat_map(|g| &g.claims).map(|c| &c.fact) {
        for (n, (label, _)) in said(f).into_iter().enumerate() {
            let at = num(f, "at");
            match out.iter_mut().find(|p| p.label == label) {
                Some(p) => p.at = p.at.max(at),
                None => out.push(Place {
                    label,
                    at,
                    fact: f.clone(),
                    n,
                }),
            }
        }
    }
    out.sort_by_key(|p| -p.at);
    out
}

impl Wiki {
    // The keys of the facts the arrows go over, from the top.
    pub fn page_order(&self, id: &str, cx: &App) -> Vec<String> {
        let Some(page) = self.page(id, cx) else {
            return Vec::new();
        };
        let data = self.page_data(id, &page, cx);
        let pending = data.pending.iter();
        pending
            .chain(data.groups.iter().flat_map(|g| &g.claims).map(|c| &c.fact))
            .map(key)
            .collect()
    }

    fn page_data(&self, id: &str, page: &Row, cx: &App) -> Rc<PageData> {
        self.page_data.get((self.hub.read(cx).stamp(), id.to_string()), || {
            let facts = self.rows("facts", cx);
            let mut groups = rules::page_claims(facts, Some(id), ANY_AGE);
            for g in &mut groups {
                g.claims.retain(|c| state(&c.fact) != Some("proposed"));
            }
            groups.retain(|g| !g.claims.is_empty());
            PageData {
                before: rules::before(facts, id, &groups),
                from: places(&groups),
                groups,
                pending: rules::proposals(facts)
                    .into_iter()
                    .filter(|f| page_of(f) == Some(id))
                    .cloned()
                    .collect(),
                mentions: Mentions::new(self.rows("items", cx), self.rows("meetings", cx), text(page, "title")),
            }
        })
    }

    fn page_menu(&self, page: &Row, data: &PageData, cx: &Context<Self>) -> Vec<Entry> {
        let mut out = Vec::new();
        let row = page.clone();
        out.push(entry("Rename", "edit", cx, move |w, window, cx| {
            w.rename(&row, window, cx)
        }));
        let words = rules::markdown(&page_title(page), &data.groups);
        out.push(entry("Copy as text", "copy", cx, move |w, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(words.clone()));
            w.say("Copied", Vec::new(), cx);
        }));
        if data.pending.len() > 1 && !self.away(cx) {
            out.extend(self.all_entries(&data.pending, &page_title(page), cx));
        }
        let row = page.clone();
        out.push(if state(page) == Some("retired") {
            entry("Restore", "history", cx, move |w, _, cx| w.restore(&row, cx)).apart()
        } else {
            entry("Put away", "archive", cx, move |w, window, cx| {
                w.archive(&row, window, cx)
            })
            .apart()
        });
        out
    }

    // Everything that waits on one page, after a question.
    pub fn all_entries(&self, list: &[Row], name: &str, cx: &Context<Self>) -> Vec<Entry> {
        let ask = |label: String, icon: &'static str, yes: bool| {
            let q = Question {
                yes,
                list: list.to_vec(),
                pages: 1,
            };
            entry(label, icon, cx, move |w, _, cx| {
                w.question = Some(q.clone());
                cx.notify();
            })
        };
        let n = list.len();
        vec![
            ask(format!("Approve all {n} of {name}"), "check-all", true).apart(),
            ask(format!("No to all {n} of {name}"), "close", false),
        ]
    }

    fn page_head(&self, page: Option<&Row>, data: Option<&PageData>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let here = page.map_or_else(|| "Gone".to_owned(), page_title);
        let list = on(cx, |w: &mut Self, window, cx| {
            if w.from_review {
                w.from_review = false;
            }
            w.go(View::Index, window, cx);
        });
        let path = Breadcrumbs::new("wiki-path").step("Library", list).here(here);
        let head = look::page_head(&c)
            .child(kit::icon("book", tokens::ICON, c.fg_muted))
            .child(div().min_w_0().child(path));
        let (Some(page), Some(data)) = (page, data) else {
            return head;
        };
        let ask = on(cx, |w: &mut Self, window, cx| w.start(Form::Ask, window, cx));
        let add = on(cx, |w: &mut Self, window, cx| w.start(Form::Fact, window, cx));
        head.child(menu::more("wiki-more", self.page_menu(page, data, cx)))
            .child(div().flex_1())
            .child(
                Button::new("wiki-ask-page", "Ask about this")
                    .icon("sparkle")
                    .round()
                    .on_click(move |_, window, cx| ask(window, cx)),
            )
            .child(
                Button::new("wiki-add-fact", "Add a fact")
                    .icon("add")
                    .round()
                    .on_click(move |_, window, cx| add(window, cx)),
            )
    }

    // A fact that waits for a yes, on top of its page.
    fn pending_el(&self, f: &Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        let k = key(f);
        let off = self.rest.now(cx) || self.away(cx);
        let old = self
            .in_place_of(f, cx)
            .map(|(label, old)| format!("{label}: {}", text(&old, "text")));
        let row = f.clone();
        let no = REASONS.map(|(label, reason)| {
            let row = row.clone();
            entry(label, "", cx, move |w, _, cx| {
                w.decide(std::slice::from_ref(&row), false, reason, cx);
            })
        });
        let yes = f.clone();
        let on = self.cursor.as_ref() == Some(&k);
        div()
            .id(SharedString::from(format!("wiki-waits-{k}")))
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .mx(-tokens::SPACE_16)
            .mt(tokens::SPACE_16)
            .px(tokens::SPACE_16)
            .py(tokens::SPACE_12)
            .rounded(tokens::R_CARD)
            .border_1()
            .border_color(if on { c.focus } else { c.border_card })
            .bg(c.surf_card)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(tokens::TEXT_SMALL)
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg_strong)
                            .child(text(f, "text").to_owned()),
                    )
                    .child(look::fact(said_line(f), c.fg_muted))
                    .children(old.map(|old| look::fact(old, c.fg_muted))),
            )
            .child(pill_menu("wiki-no", "No", off, no.into(), &c))
            .child(press(
                format!("wiki-yes-{k}"),
                "Yes, add it",
                filled,
                off,
                cx,
                move |w: &mut Self, _, cx| w.decide(std::slice::from_ref(&yes), true, None, cx),
            ))
    }

    fn fact_el(&self, claim: &Claim, title: &str, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let f = &claim.fact;
        let k = key(f);
        let on = self.cursor.as_ref() == Some(&k);
        let row = look::tall(SharedString::from(format!("claim-{k}")), &c)
            .cursor_pointer()
            .items_start()
            .when(on, |d| d.bg(c.list_selected))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(look::prose(text(f, "text").to_owned(), &c).font_weight(FontWeight::NORMAL))
                    .children(Self::contested(f).map(|t| look::fact(t, c.warn))),
            )
            .child(look::fact(ago(num(f, "at")), c.fg_muted).pt(tokens::SPACE_4));
        let entries = self.claim_acts(f, title, cx);
        opens(
            SharedString::from(format!("claim-menu-{k}")),
            row,
            Anchor::TopRight,
            entries,
        )
    }

    fn before_el(&self, f: &Row, until: i64, title: &str, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let k = key(f);
        let row = look::tall(SharedString::from(format!("before-{k}")), &c)
            .items_start()
            .child(
                look::prose(text(f, "text").to_owned(), &c)
                    .flex_1()
                    .min_w_0()
                    .text_color(c.fg_muted),
            )
            .child(look::fact(format!("Until {}", day(until, now_ms())), c.fg_muted).pt(tokens::SPACE_4));
        if state(f) != Some("retired") {
            return row.into_any_element();
        }
        let entries = self.claim_acts(f, title, cx);
        let id = SharedString::from(format!("before-menu-{k}"));
        opens(id, row.cursor_pointer(), Anchor::TopRight, entries)
    }

    fn side_el(&self, page: &Row, data: &PageData, narrow: bool, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let icon = |name: &str| kit::icon(name, tokens::ICON_ROW, c.fg_muted);
        let now = Some(text(page, "section")).filter(|s| !s.is_empty()).unwrap_or(PAGES);
        let kinds = self.kinds(cx).into_iter().map(|name| {
            let (me, to, row) = (cx.weak_entity(), name.clone(), page.clone());
            Entry::toggle(name.clone(), name == now, move |_, cx| {
                let _ = me.update(cx, |w, cx| w.move_to(&row, &to, cx));
            })
        });
        let kind = look::side_row("wiki-kind", icon(section_icon(now)), now.to_owned(), true, &c);
        let mut all = vec![opens("wiki-kind-menu", kind, Anchor::TopRight, kinds.collect())];
        let changed = self.library(cx).lines.get(&key(page)).map_or(0, |l| l.changed);
        let words = if state(page) == Some("retired") {
            Some(format!("Put away {}", ago(num(page, "updated_at"))))
        } else {
            (changed > 0).then(|| format!("Changed {}", day(changed, now_ms())))
        };
        all.extend(words.map(|t| {
            look::side_row("wiki-changed", icon("history"), t, true, &c)
                .cursor_default()
                .into_any_element()
        }));
        let from = data.from.iter().take(FEW).enumerate().map(|(i, p)| {
            let way = said(&p.fact).into_iter().nth(p.n).and_then(|(_, way)| way);
            let mark = match &way {
                Some(Way::Session(_)) => "comment",
                Some(Way::Url(_)) => "link-external",
                None => "note",
            };
            let el = look::side_row(("wiki-from", i), icon(mark), p.label.clone(), true, &c)
                .children((p.at > 0).then(|| look::fact(day(p.at, now_ms()), c.fg_muted)));
            match way {
                Some(way) => el
                    .on_click(cx.listener(move |_, _, _, cx| Self::go_way(&way, cx)))
                    .into_any_element(),
                None => el.cursor_default().into_any_element(),
            }
        });
        let from: Vec<AnyElement> = from.collect();
        // With a fact chosen by the keys, only what names that one.
        let chosen = self.cursor.as_ref().and_then(|k| self.desk.find(k, cx));
        let found: Vec<&Mention> = match &chosen {
            Some(f) => data.mentions.of(f),
            None => data.mentions.all().collect(),
        };
        // Meetings of one series have one title, and the newest of them comes first.
        let mut titles = std::collections::HashSet::new();
        let used: Vec<AnyElement> = found
            .into_iter()
            .filter(|m| titles.insert(m.title.as_str()))
            .take(FEW)
            .enumerate()
            .map(|(i, m)| {
                let task = m.kind == "task";
                let (kind, mark) = if task {
                    (Kind::Task, "mark-empty")
                } else {
                    (Kind::Meeting, "calendar")
                };
                let (profile, id) = m.key.split_once(':').unwrap_or_default();
                let (profile, id) = (profile.to_owned(), id.to_owned());
                look::side_row(("wiki-used", i), icon(mark), m.title.clone(), true, &c)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Open {
                            kind,
                            profile: profile.clone(),
                            id: id.clone(),
                            said: None,
                        });
                    }))
                    .into_any_element()
            })
            .collect();
        look::side(narrow)
            .child(look::side_group("Properties", all, &c))
            .children((!from.is_empty()).then(|| look::side_group("Comes from", from, &c)))
            .children((!used.is_empty()).then(|| look::side_group("Used in", used, &c)))
    }

    fn title_el(&self, page: &Row, c: &Colors) -> Div {
        if !self.renaming {
            return look::title(page_title(page), c);
        }
        let field = Input::new(&self.name.input)
            .appearance(false)
            .text_size(tokens::TEXT_PAGE_TITLE);
        div()
            .mx(-tokens::SPACE_12)
            .font_weight(FontWeight::SEMIBOLD)
            .child(Styled::h(field, tokens::ROW_H))
    }

    fn before_shown(&self, data: &PageData) -> usize {
        let n = data.before.len();
        if self.before_open { n } else { n.min(FEW) }
    }

    // The rows of a page with their keys, from the title down.
    fn rows_of(&self, data: &PageData, narrow: bool) -> Vec<(Item, String)> {
        let mut out = vec![(Item::Title, "title".to_owned())];
        let pending = data.pending.iter().enumerate();
        out.extend(pending.map(|(i, f)| (Item::Pending(i), format!("claim:{}", key(f)))));
        for (g, group) in data.groups.iter().enumerate() {
            out.push((Item::Heading(g), format!("heading:{}", group.heading)));
            let claims = group.claims.iter().enumerate();
            out.extend(claims.map(|(i, claim)| (Item::Claim(g, i), format!("claim:{}", key(&claim.fact)))));
        }
        let shown = self.before_shown(data);
        if !data.before.is_empty() {
            out.push((Item::BeforeHead, "before".into()));
            let rows = data.before.iter().take(shown).enumerate();
            out.extend(rows.map(|(i, (f, _))| (Item::Before(i), format!("before:{}", key(f)))));
        }
        if shown < data.before.len() {
            out.push((Item::More, "more".into()));
        }
        if out.len() == 1 {
            out.push((Item::Empty, "empty".into()));
        }
        if narrow {
            out.push((Item::Side, "side".into()));
        }
        out.push((Item::End, "end".into()));
        out
    }

    fn row_el(&self, item: Item, page: &Row, data: &PageData, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let title = page_title(page);
        match item {
            Item::Title => {
                let summary = text(page, "summary").to_owned();
                div()
                    .pt(tokens::SPACE_24)
                    .child(self.title_el(page, &c))
                    .children((!summary.is_empty()).then(|| quiet(summary, &c).pt(tokens::SPACE_4)))
                    .into_any_element()
            }
            Item::Pending(i) => self.pending_el(&data.pending[i], cx).into_any_element(),
            Item::Heading(g) => look::sect(data.groups[g].heading.clone(), "", &c).into_any_element(),
            Item::Claim(g, i) => self.fact_el(&data.groups[g].claims[i], &title, cx),
            Item::BeforeHead => look::sect("Before", "", &c).into_any_element(),
            Item::Before(i) => {
                let (f, until) = &data.before[i];
                self.before_el(f, *until, &title, cx)
            }
            Item::More => {
                let left = data.before.len() - self.before_shown(data);
                let more = pane::more("wiki-before-all", left, &c).mx(-tokens::SPACE_12);
                more.on_click(cx.listener(|w, _, _, cx| {
                    w.before_open = true;
                    cx.notify();
                }))
                .into_any_element()
            }
            Item::Empty => {
                let add = press(
                    "wiki-first-fact",
                    "Add a fact",
                    pill,
                    false,
                    cx,
                    |w: &mut Self, window, cx| {
                        w.start(Form::Fact, window, cx);
                    },
                );
                div()
                    .pt(tokens::SPACE_24)
                    .child(quiet("No facts yet", &c))
                    .child(div().flex().pt(tokens::SPACE_12).child(add))
                    .into_any_element()
            }
            Item::Side => self.side_el(page, data, true, cx).into_any_element(),
            Item::End => div().h(tokens::SPACE_48).into_any_element(),
        }
    }

    pub fn page_el(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let Some(page) = self.page(id, cx) else {
            let gone = quiet("This page is gone", &c).p(tokens::SPACE_24);
            return look::page()
                .child(self.page_head(None, None, cx))
                .child(gone)
                .into_any_element();
        };
        let data = self.page_data(id, &page, cx);
        let narrow = self.room < look::NARROW;
        let head = self.page_head(Some(&page), Some(&data), cx);
        let side = (!narrow).then(|| {
            div()
                .id("wiki-side")
                .flex_none()
                .h_full()
                .overflow_y_scroll()
                .py(tokens::SPACE_24)
                .pl(tokens::SPACE_8)
                .pr(tokens::SPACE_48)
                .child(self.side_el(&page, &data, false, cx))
        });
        let rows = self.rows_of(&data, narrow);
        let at = self.cursor.as_ref().map(|k| format!("claim:{k}"));
        let cursor = at.and_then(|k| rows.iter().position(|(_, of)| *of == k));
        let (items, keys): (Vec<Item>, Vec<String>) = rows.into_iter().unzip();
        self.list.set(keys.into_iter().map(|k| (k, None)).collect(), cursor);
        let list = self.list.view(cx.processor(move |w: &mut Self, i: usize, _, cx| {
            let el = w.row_el(items[i], &page, &data, cx);
            div().px(tokens::SPACE_48).child(el).into_any_element()
        }));
        let both = div()
            .flex()
            .flex_1()
            .min_h_0()
            .justify_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .max_w(look::TEXT_W + tokens::SPACE_48 * 2.)
                    .child(list),
            )
            .children(side);
        look::page()
            .child(head)
            .children(look::not_synced(&self.hub, "This page", &c, cx))
            .child(both)
            .into_any_element()
    }
}
