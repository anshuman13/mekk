// Home: Mordin says what matters now, each thing with what can be done at once. The rest is one line that opens, and what
// you ask him comes under it.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::Button;

use super::after::{After, after};
use super::first::Kind;
use super::inbox::{BRIEF, Card, READY, need_of, unsure};
use super::send::{Stage, draft_of, you_decide};
use super::sense::{Block, Thing, blocks};
use super::today::{Today, span_of};
use super::{Go, Home, OpenMeeting, OpenPull};
use crate::format::{capital, count_word, plural};
use crate::hub::look;
use crate::hub::meetings::rules::people_of;
use crate::hub::rows::{call_link, key, meeting_title, status_time};
use crate::hub::tasks::parts::task_title;
use crate::ops::data::{PullGroup, PullRequest};
use crate::shell::away;
use crate::sidebar::Page;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{Look, filled, on, pill, press};
use crate::theme::{Colors, Theme, keys, kit, tokens};
use crate::time::{at_hour, clock, day_end, day_start, now_ms};

const MIN: i64 = 60_000;
const DAY: i64 = 24 * 60 * MIN;
// How many things stand open, and how many of the pull requests.
const MOST: usize = 4;
const PULLS: usize = 2;
// A meeting shows from this long before it starts until as long after.
const SOON: i64 = 10 * MIN;
const POINTS: usize = 3;
// A longer reply is read on its own page before it goes.
const FITS: usize = 280;
const EVENING: i8 = 16;
const MORNING_ENDS: i8 = 11;
const LINES: usize = 3;
const COLUMN: Pixels = px(640.);
const PART_H: Pixels = px(56.);
const BUBBLE_W: Pixels = px(540.);
const LOADING: usize = 4;
const FACE: Pixels = px(48.);
const FACE_LARGE: Pixels = px(88.);

// The folded lines.
pub(super) const REST: &str = "rest";
const TASKS: &str = "tasks";

// "Morning. Two things need you."
fn opening(n: usize, more: bool, now: i64) -> String {
    let hello = if now < at_hour(now, 0, MORNING_ENDS) {
        "Morning. "
    } else {
        ""
    };
    let need = match n {
        0 => "Nothing needs you now.".to_owned(),
        1 => "One thing needs you.".to_owned(),
        n if more => format!("{} things need you first.", capital(&count_word(n))),
        n => format!("{} things need you.", capital(&count_word(n))),
    };
    format!("{hello}{need}")
}

// Mordin, who looks at you. `shut` is a blink.
fn face(size: Pixels, shut: bool, c: &Colors) -> Div {
    let eye = || {
        let high = if shut { size * 0.03 } else { size * 0.18 };
        div().w(size * 0.09).h(high).rounded_full().bg(c.on_primary)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(size * 0.14)
        .size(size)
        .rounded_full()
        .bg(linear_gradient(
            160.,
            linear_color_stop(c.primary.blend(c.on_primary.opacity(0.3)), 0.),
            linear_color_stop(c.primary, 0.8),
        ))
        .child(eye())
        .child(eye())
}

pub(super) fn pull_key(p: &PullRequest) -> String {
    format!("pull:{}", p.url)
}

fn says(words: impl Into<SharedString>, c: &Colors) -> Div {
    div().flex().child(
        div()
            .max_w(BUBBLE_W)
            .px(tokens::SPACE_16)
            .py(tokens::SPACE_8)
            .rounded(tokens::R_CARD)
            .bg(c.background_quiet)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING)
            .text_color(c.fg_strong)
            .child(words.into()),
    )
}

fn card(c: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(tokens::R_CARD)
        .border_1()
        .border_color(c.border_card)
        .bg(c.surf_card)
}

// One line of a card: what it is, what goes with it, and its button.
fn part(id: String, icon: AnyElement, title: String, line: String, quote: Option<String>, c: &Colors) -> Stateful<Div> {
    let over = c.card_hover;
    let words = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(tokens::SPACE_2)
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(title),
        )
        .children((!line.is_empty()).then(|| div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted).child(line)))
        .children(quote.map(|q| {
            div()
                .pt(tokens::SPACE_4)
                .line_height(tokens::LINE_READING)
                .text_color(c.fg)
                .child(q)
        }));
    div()
        .id(ElementId::Name(format!("front-{id}").into()))
        .flex()
        .items_center()
        .gap(tokens::SPACE_12)
        .min_h(PART_H)
        .px(tokens::SPACE_16)
        .py(tokens::SPACE_12)
        .text_size(tokens::TEXT_READING)
        .cursor_pointer()
        .hover(move |d| d.bg(over))
        .child(icon)
        .child(words)
}

fn quiet_line(words: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(tokens::H_CONTROL)
        .px(tokens::SPACE_16)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(words.into())
}

impl Home {
    // It shows on Needs you, where all that can be done with it is.
    fn open_need(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.inbox.later = false;
        self.choose(Some(k.to_owned()), window, cx);
        cx.emit(Go(Page::Needs));
    }

    // The reply that Send on Home sends: one Mordin wrote, that needs no decision and is read here in full.
    fn ready(&self, k: &str, cx: &App) -> Option<(Row, String)> {
        let row = self.item(k, cx)?;
        let draft = draft_of(&row).filter(|d| d.chars().count() <= FITS)?;
        let sure = !you_decide(&row)
            && need_of(&row).is_some_and(|n| n.kind == Kind::Drafted)
            && unsure(&row).is_none()
            && self.unsent_why(k).is_none();
        sure.then_some((row, draft))
    }

    fn unsent_why(&self, k: &str) -> Option<String> {
        let row = k.strip_prefix("task:")?;
        let own = self.sending(row).and_then(|s| match &s.stage {
            Stage::Failed(why) => Some(why.clone()),
            _ => None,
        });
        own.or_else(|| self.failed_why(row).map(str::to_owned))
    }

    fn need_part(&self, card: &Card, rests: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let k = card.key.clone();
        let failed = self.unsent_why(&k);
        let ready = self.ready(&k, cx);
        // The reply is read here, so nothing has to say that it is ready.
        let line = card.line.trim_end_matches(READY).to_owned();
        let line = failed.as_ref().map_or(line, |why| format!("Not sent: {why}"));
        let quote = ready.as_ref().map(|(_, draft)| format!("“{draft}”"));
        let tone = if card.bad || failed.is_some() {
            c.err
        } else {
            c.fg_muted
        };
        let icon = kit::icon(card.icon, tokens::ICON_ROW, tone)
            .flex_none()
            .into_any_element();
        let to_add = k
            .starts_with("after:")
            .then(|| self.to_add(&k, cx))
            .filter(|r| !r.is_empty());
        let look = self.look_of(&k);
        let button = if let Some((row, draft)) = ready {
            let off = rests || away::mordin_wait(cx).is_some();
            press(format!("front-send-{k}"), "Send", look, off, cx, move |h, _, cx| {
                cx.stop_propagation();
                h.go_out(row.clone(), draft.clone(), None, cx);
            })
        } else if let Some(rows) = to_add {
            let k = k.clone();
            press(
                format!("front-add-{k}"),
                "Add to my tasks",
                look,
                rests,
                cx,
                move |h, _, cx| {
                    cx.stop_propagation();
                    h.over(&k, rows.clone(), Vec::new(), true, cx);
                },
            )
        } else {
            let label = if k.starts_with("chat:") { "Answer" } else { "Look at it" };
            let k = k.clone();
            press(
                format!("front-open-{k}"),
                label,
                look,
                rests,
                cx,
                move |h, window, cx| {
                    cx.stop_propagation();
                    h.open_need(&k, window, cx);
                },
            )
        };
        let row = part(k.clone(), icon, card.title.clone(), line, quote, c).child(div().flex_none().child(button));
        keys::stop(row, c, cx)
            .on_click(cx.listener(move |h, _, window, cx| h.open_need(&k, window, cx)))
            .into_any_element()
    }

    fn to_add(&self, k: &str, cx: &App) -> Vec<Row> {
        let hub = self.hub.read(cx);
        let all = after(hub.rows("meetings"), hub.rows("items"), now_ms());
        all.iter().find(|a| a.key() == k).map(After::to_add).unwrap_or_default()
    }

    // Only the first thing on the page asks for a press.
    fn look_of(&self, k: &str) -> Look {
        if self.first_need.as_deref() == Some(k) {
            filled
        } else {
            pill
        }
    }

    // A task of today that belongs to a matter.
    fn task_part(r: &Row, now: i64, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let k = key(r);
        let ring = Self::check(ElementId::Name(format!("front-done-{k}").into()), r, c, cx).into_any_element();
        let due = super::today::due_of(r).filter(|at| *at < day_start(now));
        let line = due.map_or_else(
            || "Your task for today".to_owned(),
            |at| format!("Your task, due {}", crate::time::day_word(at, now)),
        );
        let open = r.clone();
        let row = part(k, ring, task_title(r), line, None, c);
        keys::stop(row, c, cx)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(super::OpenTask(open.clone()))))
            .into_any_element()
    }

    fn pull_part(&self, p: &PullRequest, rests: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let open = |merge: bool, p: &PullRequest| {
            let (dir, number) = (p.dir.clone(), p.number);
            move |cx: &mut Context<Self>| {
                cx.emit(OpenPull {
                    dir: dir.clone(),
                    number,
                    merge,
                });
            }
        };
        let id = format!("pull-{}-{}", p.project, p.number);
        let look = open(false, p);
        let can = p.group == PullGroup::Ready;
        let label = match p.group {
            PullGroup::Ready => "Merge",
            PullGroup::Review => "Review",
            _ => "Look at it",
        };
        let look_of = self.look_of(&pull_key(p));
        let act = open(can, p);
        let button = press(
            format!("front-merge-{}", p.number),
            label,
            look_of,
            rests,
            cx,
            move |_, _, cx| {
                cx.stop_propagation();
                act(cx);
            },
        );
        let stands = match p.group {
            PullGroup::Ready if p.review == "APPROVED" => "approved but not merged".to_owned(),
            PullGroup::Ready => "ready but not merged".to_owned(),
            PullGroup::Review => format!("{} asks for your review", p.author),
            PullGroup::Stopped => p.why.clone().unwrap_or_default().to_lowercase(),
            _ if p.draft => "still a draft".to_owned(),
            _ => "waits for others".to_owned(),
        };
        let line = format!("{}, {stands}", p.project);
        let tone = if p.group == PullGroup::Stopped { c.err } else { c.ok };
        let icon = kit::icon("pull-request", tokens::ICON_ROW, tone)
            .flex_none()
            .into_any_element();
        let row = part(id, icon, p.title.clone(), line, None, c).child(div().flex_none().child(button));
        keys::stop(row, c, cx)
            .on_click(cx.listener(move |_, _, _, cx| look(cx)))
            .into_any_element()
    }

    // The meeting that is about to start, with what you wrote down for it.
    fn soon<'a>(&self, t: &'a Today, now: i64) -> Option<&'a Row> {
        t.all.iter().find(|m| {
            let (starts, _) = span_of(m);
            (starts - SOON..starts + SOON).contains(&now) && !self.kept.joined.contains_key(&key(m))
        })
    }

    fn soon_el(&self, m: &Row, now: i64, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (starts, _) = span_of(m);
        let wait = (starts - now + MIN - 1) / MIN;
        let words = if wait > 0 {
            let wait = plural(usize::try_from(wait).unwrap_or(0), "minute");
            format!("{} starts in {wait}.", meeting_title(m))
        } else {
            format!("{} has started.", meeting_title(m))
        };
        let k = key(m);
        let join = call_link(m).map(|url| {
            let k = k.clone();
            press("home-join", "Join", filled, false, cx, move |h, _, cx| {
                cx.stop_propagation();
                cx.open_url(&url);
                h.kept.joined.insert(k.clone(), now_ms());
                h.kept.save(now_ms());
                cx.notify();
            })
        });
        let who = people_of(m).join(", ");
        let line = [clock(starts), who]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let icon = kit::icon("calendar", tokens::ICON_ROW, c.fg_muted)
            .flex_none()
            .into_any_element();
        let row =
            part(k.clone(), icon, meeting_title(m), line, None, c).children(join.map(|j| div().flex_none().child(j)));
        let row = keys::stop(row, c, cx).on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenMeeting(k.clone()))));
        let points = text(m, "agenda").lines().filter_map(|l| l.trim().strip_prefix("- [ ]"));
        let points: Vec<Div> = points
            .take(POINTS)
            .map(|p| quiet_line(p.trim().to_owned(), c).text_color(c.fg).pl(tokens::SPACE_40))
            .collect();
        let some = !points.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(says(words, c))
            .child(
                card(c)
                    .child(row)
                    .children(points)
                    .when(some, |d| d.pb(tokens::SPACE_12)),
            )
    }

    // Replies that wait for their Undo.
    fn going_els(&self, c: &Colors, cx: &Context<Self>) -> Vec<Div> {
        let going = self
            .sending
            .iter()
            .filter(|s| matches!(s.stage, Stage::Waits | Stage::Goes));
        going
            .filter_map(|s| {
                let (words, undo) = self.going_words(&s.row)?;
                let k = key(&s.row);
                let undo = undo.then(|| {
                    press(
                        format!("front-undo-{k}"),
                        "Undo",
                        Button::quiet,
                        false,
                        cx,
                        move |h, _, cx| {
                            h.hold_back(&k, cx);
                        },
                    )
                });
                let who = crate::hub::rows::person(&s.row);
                Some(quiet_line(format!("{who}: {words}"), c).children(undo))
            })
            .collect()
    }

    fn fold_el(&self, id: &'static str, words: String, c: &Colors, cx: &Context<Self>) -> Stateful<Div> {
        let open = self.folds.contains(id);
        let icon = if open { "chevron-down" } else { "chevron-right" };
        let fold = on(cx, move |h: &mut Self, _, cx| {
            if !h.folds.remove(id) {
                h.folds.insert(id);
            }
            cx.notify();
        });
        let strong = c.fg_strong;
        quiet_line(words, c)
            .id(ElementId::Name(format!("front-fold-{id}").into()))
            .debug_selector(move || format!("front-fold-{id}"))
            .role(Role::Button)
            .aria_expanded(open)
            .cursor_pointer()
            .hover(move |d| d.text_color(strong))
            .child(kit::icon(icon, tokens::ICON, c.fg_muted))
            .on_click(move |_, window, cx| fold(window, cx))
    }

    // The tasks of today, which can be ticked here.
    fn tasks_el(&self, t: &Today, shown: &[String], now: i64, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let d = &t.day;
        let all = d.late.iter().chain(&d.before).chain(&d.after).chain(&d.any);
        let tasks: Vec<_> = all
            .filter(|e| !e.meeting && !shown.contains(&format!("task:{}", e.key)))
            .cloned()
            .collect();
        if tasks.is_empty() {
            return None;
        }
        let late = tasks.iter().filter(|e| e.at < day_start(now)).count();
        let mut words = format!("{} for today", plural(tasks.len(), "task"));
        if late > 0 {
            words = format!("{words}, {late} late");
        }
        let open = self.folds.contains(TASKS);
        let rows: Vec<AnyElement> = if open {
            tasks.iter().filter_map(|e| self.entry(e, t, now, cx)).collect()
        } else {
            Vec::new()
        };
        let plan = open.then(|| {
            let label = if self.is_planned(t) {
                "Change the plan"
            } else {
                "Plan my day"
            };
            let plan = press(
                "plan-day",
                label,
                |b| pill(b).icon("history"),
                false,
                cx,
                |h, _, cx| h.open_plan(cx),
            );
            div().flex().px(tokens::SPACE_16).pt(tokens::SPACE_4).child(plan)
        });
        let fold = self.fold_el(TASKS, words, c, cx);
        Some(div().flex().flex_col().child(fold).children(rows).children(plan))
    }

    // What the day came to, once nothing waits.
    fn evening_el(&self, now: i64, c: &Colors, cx: &App) -> Option<Div> {
        if now < at_hour(now, 0, EVENING) {
            return None;
        }
        let items = self.hub.read(cx).rows("items");
        let mut done: Vec<&Row> = items
            .iter()
            .filter(|r| text(r, "status") == "done" && status_time(r) >= day_start(now))
            .filter(|r| !crate::hub::rows::deleted(r))
            .collect();
        done.sort_by_key(|r| std::cmp::Reverse(status_time(r)));
        let (from, to) = (day_end(now), day_end(now + DAY));
        let next = items.iter().filter(|r| {
            let due = super::today::due_of(r);
            !crate::hub::rows::deleted(r)
                && text(r, "status") == "open"
                && due.is_some_and(|at| (from..to).contains(&at))
        });
        let group = |name: &'static str, rows: Vec<String>| {
            (!rows.is_empty()).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_4)
                    .child(div().text_size(tokens::TEXT_META).text_color(c.fg_muted).child(name))
                    .children(rows.into_iter().map(|r| div().text_color(c.fg_strong).child(r)))
            })
        };
        let done = group("Done today", done.into_iter().take(LINES).map(task_title).collect());
        let next = group("Tomorrow", next.take(LINES).map(task_title).collect());
        (done.is_some() || next.is_some()).then(|| {
            card(c)
                .p(tokens::SPACE_16)
                .gap(tokens::SPACE_16)
                .text_size(tokens::TEXT_READING)
                .children(done)
                .children(next)
        })
    }

    fn rest_row(card: &Card, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let k = card.key.clone();
        let tone = if card.bad { c.err } else { c.fg_muted };
        let row = look::line(ElementId::Name(format!("front-rest-{k}").into()), c)
            .cursor_pointer()
            .child(kit::icon(card.icon, tokens::ICON_ROW, tone))
            .child(look::name(card.title.clone(), c))
            .child(look::fact(card.when.clone(), c.fg_muted));
        keys::stop(row, c, cx)
            .on_click(cx.listener(move |h, _, window, cx| h.open_need(&k, window, cx)))
            .into_any_element()
    }

    fn thing_el(&self, thing: &Thing, rests: bool, now: i64, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        match thing {
            Thing::Need(card) => self.need_part(card, rests, c, cx),
            Thing::Pull(p) => self.pull_part(p, rests, c, cx),
            Thing::Task(r) => Self::task_part(r, now, c, cx),
        }
    }

    // Things that belong together, under what the matter is.
    fn matter_head(m: &super::sense::Matter, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (home, of) = (cx.weak_entity(), m.clone());
        let apart = Entry::new("These don't belong together", "split-horizontal", move |_, cx| {
            let _ = home.update(cx, |h, cx| h.take_apart(&of, cx));
        });
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(tokens::SPACE_2)
            .child(
                div()
                    .text_size(tokens::TEXT_HEADLINE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg_strong)
                    .child(m.title.clone()),
            )
            .children((!m.why.is_empty()).then(|| {
                div()
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(c.fg_muted)
                    .child(m.why.clone())
            }));
        div()
            .flex()
            .items_start()
            .gap(tokens::SPACE_8)
            .px(tokens::SPACE_16)
            .pt(tokens::SPACE_16)
            .pb(tokens::SPACE_4)
            .child(words)
            .child(menu::more(
                SharedString::from(format!("front-matter-{}", m.id)),
                vec![apart],
            ))
    }

    fn cards_el(&self, shown: &[Block], rests: bool, now: i64, c: &Colors, cx: &mut Context<Self>) -> Vec<Div> {
        let mut out: Vec<Div> = Vec::new();
        // Things on their own share a card.
        let mut own: Vec<AnyElement> = Vec::new();
        let ruled = |parts: Vec<AnyElement>, box_: Div| {
            let last = parts.len().saturating_sub(1);
            box_.children(parts.into_iter().enumerate().map(|(i, p)| {
                div()
                    .when(i < last, |d| d.border_b_1().border_color(c.border_card))
                    .child(p)
            }))
        };
        for block in shown {
            let parts = block.things.iter().map(|t| self.thing_el(t, rests, now, c, cx));
            let parts: Vec<AnyElement> = parts.collect();
            let Some(m) = &block.matter else {
                own.extend(parts);
                continue;
            };
            if !own.is_empty() {
                out.push(ruled(std::mem::take(&mut own), card(c)));
            }
            out.push(ruled(parts, card(c).child(Self::matter_head(m, c, cx))));
        }
        if !own.is_empty() {
            out.push(ruled(own, card(c)));
        }
        out
    }

    pub(super) fn front_page(&mut self, now: i64, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let c = &c;
        let t = self.with_unsaved(now, cx).unwrap_or_else(|| self.now(cx));
        let glow = linear_gradient(
            180.,
            linear_color_stop(c.primary.opacity(0.1), 0.),
            linear_color_stop(c.primary.opacity(0.), 0.6),
        );
        let page = look::page()
            .bg(glow)
            .rounded_t(tokens::R_CARD)
            .child(look::head("home", "Home", c).border_0())
            .children(look::not_synced(&self.hub, "Your day", c, cx))
            .children(self.unsaved_el(&t, c, cx));
        let Some((keys, _)) = self.listed(&t, cx) else {
            let bars = kit::loading_lines("home-loading", LOADING);
            return page.child(div().w_full().max_w(COLUMN).mx_auto().p(tokens::SPACE_24).child(bars));
        };
        let keys: Vec<String> = keys.into_iter().filter(|k| k != BRIEF).collect();
        let needs = keys.iter().filter_map(|k| self.card(k, &t, cx)).map(Thing::Need);
        let merges = self.pulls.iter().filter(|p| p.group == PullGroup::Ready).take(PULLS);
        let things: Vec<Thing> = needs.chain(merges.cloned().map(Thing::Pull)).collect();
        let matters = super::sense::matters(self.hub.read(cx).rows("briefs"));
        let all = blocks(things, &matters, &t.tasks, &self.pulls);
        let (shown, rest) = all.split_at(all.len().min(MOST));
        let shown_keys: Vec<String> = shown.iter().flat_map(|b| &b.things).map(Thing::key).collect();
        self.first_need = shown_keys.first().cloned();
        // A press on what just moved up would answer another one.
        let rests = self.rest.of(&shown_keys.join(" "), cx);
        let n = shown.len();
        let cards = self.cards_el(shown, rests, now, c, cx);
        let rest: Vec<&Thing> = rest.iter().flat_map(|b| &b.things).collect();
        let soon = self.soon(&t, now).cloned();
        let soon = soon.map(|m| self.soon_el(&m, now, c, cx));
        let going = self.going_els(c, cx);
        let tasks = self.tasks_el(&t, &shown_keys, now, c, cx);
        let said = self.said.clone();
        let more = (!rest.is_empty()).then(|| {
            let words = if rest.len() == 1 {
                "One more can wait".to_owned()
            } else {
                format!("{} more can wait", capital(&count_word(rest.len())))
            };
            let open = self.folds.contains(REST);
            let rows: Vec<AnyElement> = if open {
                let rows = rest.iter().map(|thing| match thing {
                    Thing::Need(card) => Self::rest_row(card, c, cx),
                    other => self.thing_el(other, rests, now, c, cx),
                });
                rows.collect()
            } else {
                Vec::new()
            };
            div()
                .flex()
                .flex_col()
                .child(self.fold_el(REST, words, c, cx))
                .children(rows)
        });
        let calm = n == 0 && soon.is_none() && going.is_empty();
        let evening = calm.then(|| self.evening_el(now, c, cx)).flatten();
        let column = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(COLUMN + tokens::SPACE_48)
            .mx_auto()
            .px(tokens::SPACE_24)
            .pb(tokens::SPACE_24)
            .gap(tokens::SPACE_12);
        let blink = self.blinks;
        let column = if calm && evening.is_none() && said.is_none() {
            let line = self
                .trouble
                .back(now)
                .unwrap_or("Mordin says so when something does")
                .to_owned();
            let hero = div()
                .flex()
                .flex_col()
                .items_center()
                .gap(tokens::SPACE_8)
                .pt(px(120.))
                .pb(tokens::SPACE_32)
                .child(div().pb(tokens::SPACE_16).child(face(FACE_LARGE, blink, c)))
                .child(
                    div()
                        .text_size(tokens::TEXT_PAGE_TITLE)
                        .line_height(tokens::LINE_TITLE)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.fg_strong)
                        .child("Nothing needs you"),
                )
                .child(div().text_color(c.fg_muted).child(line));
            column.child(hero)
        } else {
            let top = div()
                .flex()
                .justify_center()
                .pb(tokens::SPACE_8)
                .child(face(FACE, blink, c));
            let words = if evening.is_some() {
                "That was the day. Nothing is left that needs you.".to_owned()
            } else {
                opening(n, !rest.is_empty(), now)
            };
            let line = (n > 0 || soon.is_none()).then(|| says(words, c));
            column
                .child(top)
                .children(soon)
                .children(line)
                .children(cards)
                .children(evening)
                .children(going)
        };
        // What you just asked comes into view. What stood there when the page opened does not move it.
        let words = said.as_ref().map(|s| s.1.clone());
        if self.heard.as_ref().is_some_and(|had| *had != words) && words.is_some() {
            self.scroll.scroll_to_bottom();
        }
        self.heard = Some(words);
        page.child(
            div()
                .id("home-list")
                .debug_selector(|| "home-list".into())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(column.children(more).children(tasks).children(said.map(|s| s.0))),
        )
    }
}
