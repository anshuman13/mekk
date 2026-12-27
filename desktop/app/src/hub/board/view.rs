// How the Board draws: the page that is open, and the tasks as cards in columns.
use std::rc::Rc;

use gpui_kit::base::{Scrollbar, ScrollbarMode};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::list::made_text;
use super::looks::{Fact, Look};
use super::picked::Ask;
use super::rules::{CANCELED, COLUMNS, Card, FIRST_COLUMN, column_label};
use super::{Board, COLUMN_GAP, COLUMN_W, CONTEXT, CardDrag, Shown, bar};
use crate::hub::lead::foot;
use crate::theme::Colors;
use crate::theme::icons::CANCELED_MARK;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::press::press;
use crate::theme::{Theme, kit, tokens};
use tilework_gpui::Button;

const HEAD_H: Pixels = px(46.);
const CARD_GAP: Pixels = px(7.5);
// In a page narrower than this a task has its status and project under the title.
const NARROW: Pixels = px(820.);
const LOADING: usize = 6;
// A card dragged this near an edge scrolls what is behind it, by this much for each move of the pointer.
const EDGE: Pixels = px(40.);
const STEP: Pixels = px(12.);

pub(super) fn titled(card: &Card) -> String {
    if card.title.is_empty() {
        "Untitled".to_owned()
    } else {
        card.title.clone()
    }
}

// The icon of a column and its colour.
pub(super) fn mark_of(col: &str, c: &Colors) -> (&'static str, Hsla) {
    match col {
        "planned" => ("mark-empty", c.fg_muted),
        "building" => ("mark-half", c.mark_going),
        "done" => ("pass-filled", c.mark_done),
        CANCELED => (CANCELED_MARK, c.fg_muted),
        _ => ("mark-dashed", c.fg_muted),
    }
}

pub(super) fn status_mark(col: &str, c: &Colors) -> Svg {
    let (name, color) = mark_of(col, c);
    kit::icon(name, tokens::ICON_ROW, color)
}

// A scroll bar that always shows while there is more than fits.
pub(super) fn thin(id: impl Into<ElementId>, bar: Scrollbar, c: &Colors) -> Scrollbar {
    let (thumb, held) = (c.scroll_thumb, c.control.opacity(0.6));
    bar.id(id).mode(ScrollbarMode::Always).styles(move |s| {
        s.track(|t| {
            t.width(tokens::SPACE_8)
                .bg(transparent_black())
                .border_color(transparent_black())
        })
        .thumb(|t| {
            t.bg(thumb)
                .width(tokens::SPACE_4)
                .inset(tokens::SPACE_2)
                .radius(tokens::SPACE_2)
        })
        .thumb_hover(|t| t.bg(held))
        .thumb_active(|t| t.bg(held))
    })
}

// How far to scroll for a pointer at `p` between `lo` and `hi`: negative near the start.
pub(super) fn nudge(p: Pixels, lo: Pixels, hi: Pixels) -> Pixels {
    if p < lo + EDGE {
        -STEP
    } else if p > hi - EDGE {
        STEP
    } else {
        px(0.)
    }
}

// A column without its rows.
fn lane(c: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(COLUMN_W)
        .h_full()
        .overflow_hidden()
        .rounded(tokens::R_CONTROL)
        .bg(c.background_lane)
}

impl Board {
    fn card_el(&self, card: &Card, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let (picked, here) = (
            self.picked.has(&card.id),
            self.cursor.as_deref() == Some(card.id.as_str()),
        );
        let id = card.id.clone();
        let title = titled(card);
        let drag = CardDrag {
            id: card.id.clone(),
            title: title.clone(),
        };
        let ground = match (picked, here) {
            (true, true) => c.background_picked_hover,
            (true, false) => c.background_picked,
            (false, true) => c.background_row_hover,
            (false, false) => c.background_lane_card,
        };
        let over = if picked {
            c.background_picked_hover
        } else {
            c.background_row_hover
        };
        let shown = self.shown(cx);
        let facts = self.facts_el(card, look, &shown, cx);
        let made = look.shows(Fact::Created).then(|| {
            div()
                .pl(tokens::SPACE_4)
                .text_size(tokens::TEXT_META)
                .line_height(tokens::LINE_SMALL)
                .text_color(c.fg_muted)
                .child(format!("Created {}", made_text(card.made, crate::time::now_ms())))
        });
        let el = div()
            .id(SharedString::from(format!("card-{}", card.id)))
            .debug_selector(|| format!("card-{title}"))
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .px(tokens::SPACE_8)
            .pt(tokens::SPACE_8)
            .pb(tokens::SPACE_12)
            .rounded(tokens::R_CONTROL)
            .border_1()
            .border_color(if picked { c.border_picked } else { c.border })
            .bg(ground)
            .hover(move |d| d.bg(over))
            .text_size(tokens::TEXT_SMALL)
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(tokens::SPACE_6)
                    .px(tokens::SPACE_4)
                    .children(look.shows(Fact::Status).then(|| {
                        let id = id.clone();
                        div()
                            .id(SharedString::from(format!("card-status-{id}")))
                            .flex_none()
                            .pt(tokens::SPACE_2)
                            .child(status_mark(card.column, &c))
                            .on_click(cx.listener(move |b, _, _, cx| {
                                cx.stop_propagation();
                                b.ask_of(&id, Ask::Status, cx);
                            }))
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg_strong)
                            .line_height(tokens::LINE_SMALL)
                            .line_clamp(4)
                            .text_ellipsis()
                            .child(title),
                    ),
            )
            .children((!facts.is_empty()).then(|| div().flex().flex_wrap().gap(tokens::SPACE_4).children(facts)))
            .children(made)
            .on_drag(drag, |d, _, _, cx| {
                let title = d.title.clone();
                cx.new(|_| kit::Dragged::new(title))
            })
            .on_click(cx.listener(move |b, e: &ClickEvent, window, cx| {
                let keys = e.modifiers();
                if keys.shift || keys.platform {
                    b.pick(&id, keys.shift, cx);
                } else {
                    b.open(&id, window, cx);
                }
            }));
        menu::on_right_click(&card.id, el, Rc::new(self.card_menu(card, &c, cx)))
    }

    // Row `at` of a column's list: the cards, then the room under them.
    fn row_el(&self, col: &'static str, cards: &[Card], at: usize, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let row = div().relative().px(tokens::SPACE_8).pb(CARD_GAP);
        let here = cx.has_active_drag() && self.over == Some((col, at));
        let row = row.when(here, |d| {
            let line = div().absolute().top_0().h(tokens::SPACE_2).bg(c.primary);
            d.child(line.left(tokens::SPACE_8).right(tokens::SPACE_8))
        });
        let Some(card) = cards.get(at) else {
            return row.h(tokens::SPACE_8);
        };
        row.child(self.card_el(card, &self.look.clone(), cx))
            .on_drag_move(cx.listener(move |b, e: &DragMoveEvent<CardDrag>, _, _| {
                let p = e.event.position;
                // Not the part of a card that is scrolled under the column's head.
                if b.over.is_some_and(|(to, _)| to == col) && e.bounds.contains(&p) {
                    b.over = Some((col, at + usize::from(p.y > e.bounds.center().y)));
                }
            }))
    }

    // The keys of a column's rows, for its list, and the row of the card the keys act on.
    fn set_rows(&self, i: usize, cards: &[Card]) {
        let rows = cards.iter().map(|card| (format!("card:{}", card.id), None));
        self.lists[i].set(
            rows.chain([("end".to_string(), None)]).collect(),
            cards.iter().position(|card| self.cursor.as_ref() == Some(&card.id)),
        );
    }

    fn column_head(&self, col: &'static str, n: Option<usize>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let me = cx.entity().downgrade();
        let all = Entry::new("Select all", "check-all", move |_, cx| {
            let _ = me.update(cx, |b, cx| b.pick_column(col, cx));
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_8)
            .h(HEAD_H)
            .mb(tokens::SPACE_8)
            .pl(tokens::SPACE_12)
            .pr(tokens::SPACE_12)
            .text_size(tokens::TEXT_SMALL)
            .child(status_mark(col, &c))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg)
                    .child(column_label(col)),
            )
            .children(n.map(|n| div().text_color(c.fg_muted).child(n.to_string())))
            .child(div().flex_1())
            .children(n.map(|_| {
                div()
                    .flex()
                    .child(menu::more(SharedString::from(format!("board-more-{col}")), vec![all]))
                    .child(
                        kit::icon_button(SharedString::from(format!("board-add-{col}")), "New task", "add", &c)
                            .tip("New task")
                            .on_click(cx.listener(move |b, _, window, cx| b.new_task(col, window, cx))),
                    )
            }))
    }

    fn column_el(&self, i: usize, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let (col, cards) = &shown.columns[i];
        let (col, n) = (*col, cards.len());
        self.set_rows(i, cards);
        let rows = shown.clone();
        let list = self.lists[i].view(cx.processor(move |b: &mut Self, at: usize, _, cx| {
            b.row_el(col, &rows.columns[i].1, at, cx).into_any_element()
        }));
        lane(&c)
            // Before the cards see the move, so the place is the column's end while the pointer is under them all.
            .on_drag_move(cx.listener(move |b, e: &DragMoveEvent<CardDrag>, _, _| {
                let p = e.event.position;
                if e.bounds.contains(&p) {
                    let top = e.bounds.top() + HEAD_H + tokens::SPACE_8;
                    if p.y < top {
                        b.over = None;
                        return;
                    }
                    b.over = Some((col, n));
                    b.lists[i].scroll_by(nudge(p.y, top, e.bounds.bottom()));
                }
            }))
            .on_drop(cx.listener(|b, d: &CardDrag, _, cx| b.drop_card(d, cx)))
            .child(self.column_head(col, Some(n), cx))
            .child(div().relative().flex_1().min_h_0().child(list).child(thin(
                ("board-bar", i),
                self.lists[i].bar(),
                &c,
            )))
    }

    // The columns while the rows are read for the first time.
    fn waiting_el(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let card = || {
            div()
                .mx(tokens::SPACE_8)
                .mb(CARD_GAP)
                .p(tokens::SPACE_12)
                .rounded(tokens::R_CONTROL)
                .border_1()
                .border_color(c.border)
                .bg(c.background_lane_card)
                .child(
                    div()
                        .h(tokens::ICON)
                        .w(relative(0.75))
                        .rounded(tokens::R_ROW)
                        .bg(c.card_hover),
                )
        };
        lane(&c)
            .child(self.column_head(COLUMNS[i], None, cx))
            .children((0..COLUMNS.len() - i).map(|_| card()))
    }

    // The columns that show, by their place in COLUMNS.
    pub(super) fn lanes(&self, shown: &Shown, cx: &App) -> Vec<usize> {
        let (reading, dragging) = (self.hub.read(cx).reading(), cx.has_active_drag());
        let on = |i: &usize| {
            let (col, cards) = &shown.columns[*i];
            reading || self.look.lane(col, cards.len(), dragging)
        };
        (0..COLUMNS.len()).filter(on).collect()
    }

    fn columns_el(&self, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let waiting = self.hub.read(cx).reading();
        let lanes = self.lanes(shown, cx);
        let n = lanes.len() as f32;
        let columns: Vec<Div> = lanes
            .into_iter()
            .map(|i| {
                if waiting {
                    self.waiting_el(i, cx)
                } else {
                    self.column_el(i, shown, cx)
                }
            })
            .collect();
        let row = div()
            .flex()
            .flex_none()
            .h_full()
            .w(COLUMN_W * n + COLUMN_GAP * (n - 1.).max(0.) + tokens::SPACE_8 * 2.)
            .gap(COLUMN_GAP)
            .px(tokens::SPACE_8)
            .pb(tokens::SPACE_8)
            .children(columns);
        let scroller = kit::sideways(div().id("board-scroll"), &self.scroll)
            .flex()
            .size_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .on_drag_move(cx.listener(|b, e: &DragMoveEvent<CardDrag>, _, cx| {
                b.over = None;
                let by = nudge(e.event.position.x, e.bounds.left(), e.bounds.right());
                let at = b.scroll.offset();
                let x = (at.x - by).max(-b.scroll.max_offset().x).min(px(0.));
                b.scroll.set_offset(point(x, at.y));
                cx.notify();
            }))
            .child(row);
        div().relative().flex_1().min_h_0().child(scroller).child(thin(
            "board-bar-x",
            Scrollbar::horizontal(&self.scroll),
            &c,
        ))
    }

    pub(super) fn empty_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let hub = self.hub.read(cx);
        let failed = hub.unsynced.is_some();
        let state = hub.empty_state(
            "project",
            "No tasks yet",
            "A task here is something you want built.",
            &c,
        );
        div().child(state).children((!failed).then(|| {
            foot([press(
                "board-first",
                "New task",
                Button::primary,
                false,
                cx,
                |b, window, cx| {
                    b.new_task(FIRST_COLUMN, window, cx);
                },
            )])
        }))
    }
}

impl Board {
    fn board_el(&self, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let reading = self.hub.read(cx).reading();
        let body = if shown.cards.is_empty() && !reading {
            self.empty_el(cx).flex_1().px(tokens::SPACE_16).pt(tokens::SPACE_8)
        } else if self.look.columns {
            self.columns_el(shown, cx)
        } else if reading {
            div()
                .flex_1()
                .px(tokens::SPACE_16)
                .child(kit::loading_lines("board-loading", LOADING))
        } else {
            self.groups_el(&shown.groups, &self.list, &self.look.clone(), shown.hidden, cx)
        };
        bar::page()
            .child(self.head_el(cx))
            .child(self.bar_el(shown, cx))
            .children(self.filters_el(shown, cx))
            .child(body)
            .child(self.picked_bar(cx))
    }
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let shown = self.shown(cx);
        let page = if let Some(open) = &self.task {
            let narrow = self.room < NARROW;
            let room = self.room;
            open.page.update(cx, |p, _| (p.narrow, p.room) = (narrow, room));
            div().size_full().child(open.page.clone())
        } else if self.find.on {
            self.find_el(cx)
        } else if self.projects.on || self.projects.open.is_some() {
            self.projects_el(&shown, cx)
        } else {
            self.board_el(&shown, cx)
        };
        let close = cx.listener(|b, undo: &bool, _, cx| b.close_note(*undo, cx));
        let note = self.note.el("board-note", close, &c);
        div()
            .id("board")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|b, _: &super::Up, window, cx| b.step(0, -1, window, cx)))
            .on_action(cx.listener(|b, _: &super::Down, window, cx| b.step(0, 1, window, cx)))
            .on_action(cx.listener(|b, _: &super::Left, window, cx| b.step(-1, 0, window, cx)))
            .on_action(cx.listener(|b, _: &super::Right, window, cx| b.step(1, 0, window, cx)))
            .on_action(cx.listener(|b, _: &super::MoveUp, _, cx| b.shift(0, -1, cx)))
            .on_action(cx.listener(|b, _: &super::MoveDown, _, cx| b.shift(0, 1, cx)))
            .on_action(cx.listener(|b, _: &super::MoveLeft, _, cx| b.shift(-1, 0, cx)))
            .on_action(cx.listener(|b, _: &super::MoveRight, _, cx| b.shift(1, 0, cx)))
            .on_action(cx.listener(|b, _: &super::Open, window, cx| {
                if b.task.is_none() {
                    b.enter(window, cx);
                }
            }))
            .on_action(cx.listener(|b, _: &super::FindTask, window, cx| {
                if !b.projects.on {
                    b.open_find(window, cx);
                }
            }))
            .on_action(cx.listener(Self::back))
            .map(|d| self.pick_keys(d, cx))
            .size_full()
            .child(kit::noted(page, note))
            .children(self.ask_el(cx))
    }
}
