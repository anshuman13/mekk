// How the page of a task draws: the way back to the Board, the title and description in one column, and Status and
// Project beside them.
use gpui_kit::component::input::{Enter, Input, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::text;

use super::bar::page_head;
use super::body::Piece;
use super::rules::{COLUMNS, column_label};
use super::sketch::PartKind;
use super::task::{TaskEvent, TaskPage};
use super::view::{mark_of, titled};
use crate::hub::rows::written;
use crate::theme::Colors;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;
use tilework_gpui::Breadcrumbs;
use tilework_gpui::menu::Choose;

const TEXT_W: Pixels = px(782.);
const RAIL_W: Pixels = px(336.);
// In a page narrower than this the sides are smaller.
const MIDDLE: Pixels = px(1050.);
const RAIL_NARROW_W: Pixels = px(200.);
const READING: Pixels = tokens::TEXT_READING;

// A field without a frame, whose text starts where the rest of the column does.
pub(super) fn plain(field: Textarea) -> Div {
    div()
        .mx(-tokens::SPACE_8)
        .my(-tokens::SPACE_8)
        .child(field.appearance(false))
}

// The heading of a part under the description.
pub(super) fn part_head(c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_4)
        .h(tokens::H_CONTROL)
        .mb(tokens::SPACE_8)
        .text_size(tokens::TEXT_SMALL)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_muted)
}

pub(super) const LINE_H: Pixels = px(36.);

impl TaskPage {
    fn head_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let title = match &self.seen.card {
            None => "New task",
            Some(card) if card.title.is_empty() => "Untitled",
            Some(card) => card.title.as_str(),
        };
        let step = |id: &'static str, icon: &str, tip: &'static str, by: i32, on: bool| {
            if !on {
                return kit::icon_button_off(id, tip, icon, c);
            }
            kit::icon_button(id, tip, icon, c)
                .debug_selector(move || id.into())
                .tip(tip)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(TaskEvent::Step(by))))
        };
        let (at, n) = self.seen.place.unwrap_or_default();
        let steps = [
            step("task-next", "arrow-down", "Next", 1, at < n),
            step("task-previous", "arrow-up", "Previous", -1, at > 1),
        ];
        let mut path = Breadcrumbs::new("task-path").step(self.seen.root, on(cx, |_, _, cx| cx.emit(TaskEvent::Root)));
        if let Some(name) = &self.seen.from {
            path = path.step(name.clone(), on(cx, |_, _, cx| cx.emit(TaskEvent::Close)));
        }
        if let Some(card) = &self.seen.parent {
            let id = card.id.clone();
            path = path.step(
                titled(card),
                on(cx, move |_, _, cx| cx.emit(TaskEvent::Open(id.clone()))),
            );
        }
        page_head(c)
            .child(div().flex_1().min_w_0().child(path.here(title.to_owned())))
            .children(
                self.seen
                    .place
                    .map(|(at, n)| div().flex_none().text_color(c.fg_muted).child(format!("{at} / {n}"))),
            )
            .children(self.seen.place.is_some().then_some(steps).into_iter().flatten())
    }

    fn written(&self, field: &str) -> String {
        let card = self.seen.card.as_ref();
        card.map_or_else(String::new, |card| written(&card.row, field, now_ms()))
    }

    fn title_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let row = self.seen.card.as_ref().map_or("", |card| &card.title);
        let from = self.written("title");
        let changed = self.title.line(
            "task-title-line",
            row,
            &from,
            cx.listener(|p, pick, window, cx| p.settle(true, *pick, window, cx)),
            c,
            cx,
        );
        div()
            .debug_selector(|| "task-title".into())
            .capture_action(cx.listener(|p, _: &Enter, window, cx| {
                cx.stop_propagation();
                p.title_done(window, cx);
            }))
            .mb(tokens::SPACE_12)
            .child(plain(
                Textarea::new(&self.title.input)
                    .text_size(tokens::TEXT_PAGE_TITLE)
                    .line_height(tokens::LINE_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.fg_strong),
            ))
            .children(changed)
    }

    fn body_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let row = self.seen.card.as_ref().map_or("", |card| text(&card.row, "text"));
        let from = self.written("text");
        let changed = self.body.line(
            "task-text-line",
            row,
            &from,
            cx.listener(|p, pick, window, cx| p.settle(false, *pick, window, cx)),
            c,
            cx,
        );
        let body = self.body.input.clone();
        let n = body.read(cx).pieces.len();
        let pieces: Vec<AnyElement> = (0..n)
            .map(|i| {
                let kind = match &body.read(cx).pieces[i] {
                    Piece::Text { input, .. } => {
                        let field = Textarea::new(input)
                            .text_size(READING)
                            .line_height(tokens::LINE_READING)
                            .on_paste({
                                let me = cx.entity().downgrade();
                                move |item, window, cx| {
                                    me.update(cx, |p, cx| p.paste(item, window, cx)).unwrap_or_default()
                                }
                            });
                        return plain(field).into_any_element();
                    }
                    Piece::Link(part) => part.kind.clone(),
                };
                match kind {
                    PartKind::Sketch { slug, screen, .. } => {
                        self.sketch_el(i, &(slug, screen), c, cx).into_any_element()
                    }
                    PartKind::Image { name, path } => self.image_el(i, &name, &path, c, cx),
                    PartKind::Text => div().into_any_element(),
                }
            })
            .collect();
        div().children(pieces).children(changed)
    }

    // The sketches in the description and the chats that drew them, and what the description can get.
    fn resources_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let sketches: Vec<(String, String, String)> = self
            .body
            .input
            .read(cx)
            .links()
            .filter_map(|(_, kind)| match kind {
                PartKind::Sketch { name, slug, screen } => Some((name.clone(), slug.clone(), screen.clone())),
                _ => None,
            })
            .collect();
        let act = |label: &'static str, icon: &'static str, run: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let me = cx.entity().downgrade();
            Entry::new(label, icon, move |window, cx| {
                let _ = me.update(cx, |p, cx| run(p, window, cx));
            })
        };
        let mut adds = Vec::new();
        // The menu of a sketch has the rest for a task that has one.
        if sketches.is_empty() {
            adds.push(act("Link a sketch", "panels", |p, window, cx| {
                p.choose_sketch(None, window, cx)
            }));
            adds.push(act("Draw one", "edit", |p, window, cx| p.open_first(window, cx)));
        }
        adds.push(act("Add image", "file-media", |p, window, cx| {
            p.choose_images(window, cx)
        }));
        let line = |id: String, icon: &'static str, label: String| {
            let over = c.background_row_hover;
            div()
                .id(SharedString::from(id))
                .flex()
                .items_center()
                .gap(tokens::SPACE_8)
                .h(LINE_H)
                .px(tokens::SPACE_4)
                .rounded(tokens::R_CONTROL)
                .text_size(tokens::TEXT_SMALL)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .cursor_pointer()
                .hover(move |d| d.bg(over))
                .child(kit::icon(icon, tokens::ICON, c.fg_muted))
                .child(div().min_w_0().truncate().child(label))
        };
        let mut rows = Vec::new();
        for (name, slug, screen) in sketches {
            let key = (slug, screen);
            let chat = self
                .sketches
                .get(&key)
                .and_then(|s| s.shown())
                .and_then(|(s, _)| s.chat.clone());
            let id = format!("resource-{}-{}", key.0, key.1);
            let shows = key.clone();
            rows.push(
                line(id.clone(), "edit", format!("Sketch: {name}"))
                    .on_click(cx.listener(move |p, _, window, cx| p.set_larger(Some(shows.clone()), window, cx))),
            );
            if let Some(chat) = chat {
                rows.push(
                    line(format!("{id}-chat"), "comment-discussion", format!("Chat: {name}"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(TaskEvent::Chat(chat.clone())))),
                );
            }
        }
        let adds = menu::icon("task-add", "add", "Add a resource", adds);
        div()
            .mt(tokens::SPACE_24)
            .child(part_head(c).child("Resources").child(div().flex_1()).child(adds))
            .children(rows)
    }

    fn create_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let button = if !self.is_new() {
            return None;
        } else if self.waits_for(cx).is_some() {
            kit::primary_off("task-create", "Create task", "", c)
        } else {
            kit::primary("task-create", "Create task", "", c)
                .debug_selector(|| "task-create".into())
                .on_click(cx.listener(|_, _, _, cx| cx.emit(TaskEvent::Create)))
        };
        Some(div().flex().mt(tokens::SPACE_24).child(button.h(tokens::H_LIST)))
    }

    fn rail_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let entry = |label: &str, on: bool, event: fn(&str) -> TaskEvent| {
            let (me, value) = (cx.entity().downgrade(), label.to_owned());
            Entry::toggle(label.to_owned(), on, move |_, cx| {
                let _ = me.update(cx, |_, cx| cx.emit(event(&value)));
            })
        };
        let width = if self.room < MIDDLE { RAIL_NARROW_W } else { RAIL_W };
        let status = COLUMNS.into_iter().map(|col| {
            let me = cx.entity().downgrade();
            let (icon, color) = mark_of(col, c);
            Entry::toggle(column_label(col), col == self.seen.column, move |_, cx| {
                let _ = me.update(cx, |_, cx| cx.emit(TaskEvent::Column(col)));
            })
            .mark(icon, color)
        });
        let chosen = self.seen.project.as_deref();
        // One that was just named has no other task yet.
        let named = self.seen.project.iter().filter(|p| !self.seen.projects.contains(p));
        let projects = named.chain(&self.seen.projects).map(|p| {
            // The chosen one again takes the task out of it.
            if chosen == Some(p.as_str()) {
                entry(p, true, |_| TaskEvent::Project(None)).mark("cube", c.fg_muted)
            } else {
                entry(p, false, |p| TaskEvent::Project(Some(p.to_owned()))).mark("cube", c.fg_muted)
            }
        });
        let me = cx.entity().downgrade();
        let new = Entry::new("New project", "", move |window, cx| {
            let _ = me.update(cx, |p, cx| p.name_project(window, cx));
        })
        .mark("add", c.fg_muted);
        let part = |label: &'static str, value: AnyElement| {
            div()
                .mb(tokens::SPACE_24)
                .child(
                    div()
                        .ml(tokens::SPACE_8)
                        .mb(tokens::SPACE_4)
                        .text_size(tokens::TEXT_SMALL)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.fg_muted)
                        .child(label),
                )
                .child(value)
        };
        let narrow = self.narrow;
        // In the page the values are pills beside each other.
        let look = move |choose: Choose| {
            if narrow {
                choose.round()
            } else {
                choose.width(width).quiet()
            }
        };
        let status = look(menu::choose("task-status", status.collect()));
        let project = if let Some((input, _)) = &self.naming {
            kit::field(c)
                .debug_selector(|| "task-new-project".into())
                .child(Input::new(input).appearance(false))
                .into_any_element()
        } else {
            let entries = projects.chain([new.apart()]).collect();
            look(menu::choose("task-project", entries).none("Add to a project")).into_any_element()
        };
        // A subtask is in the project of its task.
        let own = self.seen.parent.is_none();
        if self.narrow {
            return div()
                .flex()
                .flex_wrap()
                .gap(tokens::SPACE_8)
                .mb(tokens::SPACE_16)
                .child(status)
                .children(own.then_some(project));
        }
        div()
            .flex_none()
            .w(width)
            .pt(tokens::SPACE_4)
            .child(part("Properties", status.into_any_element()))
            .children(own.then(|| part("Project", project)))
    }

    // The list of designs over the page.
    fn picker_el(&self, c: &Colors) -> Option<Div> {
        let list = self.picking()?.clone();
        Some(
            div()
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(80.))
                .px(tokens::SPACE_24)
                .bg(c.surf_bg.opacity(0.6))
                .child(list),
        )
    }
}

impl Render for TaskPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        self.follow_larger(window, cx);
        cx.defer_in(window, |p, window, cx| {
            p.want_pictures(window, cx);
            p.follow_failures(window, cx);
        });
        if let Some(larger) = self.larger_el(&c, cx) {
            return larger.into_any_element();
        }
        let note = self.note.clone().map(|text| kit::error_line(text, &c).px_0());
        let adding = (self.adding > 0).then(|| kit::hint_line("Adding…", &c).px_0());
        let over = c.list_hover;
        let (narrow, middle) = (self.narrow, self.room < MIDDLE);
        let article = div()
            .flex_1()
            .min_w_0()
            .max_w(TEXT_W)
            .child(self.title_el(&c, cx))
            .children(narrow.then(|| self.rail_el(&c, cx)))
            .child(self.body_el(&c, cx))
            .children(adding)
            .children(note)
            .children(self.subtasks_el(&c, cx))
            .child(self.resources_el(&c, cx))
            .children(self.first_el(&c, cx))
            .children(self.create_el(&c, cx));
        let page = div()
            .id("task-scroll")
            .debug_selector(|| "board-task".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.scroll)
            .drag_over::<ExternalPaths>(move |d, _, _, _| d.bg(over))
            .on_drop(cx.listener(|p, files: &ExternalPaths, window, cx| {
                p.add_paths(files.paths().to_vec(), window, cx);
            }))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(if middle { px(40.) } else { px(66.) })
                    .pt(if narrow { tokens::SPACE_24 } else { px(60.) })
                    .pl(if narrow {
                        tokens::SPACE_24
                    } else if middle {
                        px(60.)
                    } else {
                        px(132.)
                    })
                    .pr(if narrow {
                        tokens::SPACE_24
                    } else {
                        tokens::SPACE_24 + tokens::SPACE_16
                    })
                    .pb(tokens::SPACE_48)
                    .child(article)
                    .children((!narrow).then(|| self.rail_el(&c, cx))),
            );
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(c.surf_bg)
            .child(self.head_el(&c, cx))
            .child(page)
            .children(self.picker_el(&c))
            .into_any_element()
    }
}
