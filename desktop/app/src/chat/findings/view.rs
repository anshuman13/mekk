use gpui_kit::prelude::*;
use gpui_kit::*;

use super::Findings;
use super::rules::{file, found, key, line as says, none, weight};
use crate::chat::composer::message;
use crate::chat::head;
use crate::chat::start;
use crate::chat::work::not_read;
use crate::diff::{card_head, code_text};
use crate::hub::look;
use crate::hub::pair::search_row;
use crate::protocol::Finding;
use crate::shell::frames;
use crate::store::Store;
use crate::theme::icons::CANCELED_MARK;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Colors, Theme, kit, tokens};
use tilework_gpui::{Breadcrumbs, Button, Choices};

const WEIGHTS: [&str; 2] = ["Serious", "Small"];
const ROW: Pixels = px(36.);

fn box_line(text: String, act: impl IntoElement, c: &Colors) -> Div {
    div()
        .debug_selector(|| "findings-line".into())
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(ROW)
        .pl(tokens::SPACE_12)
        .pr(tokens::SPACE_6)
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg)
        .child(div().flex_1().min_w_0().child(text))
        .child(act)
}

// Over the box: the way into what the last review found while some of it waits, else the offer to review the changes you
// kept.
pub fn over_box(findings: &Entity<Findings>, store: &Entity<Store>, offers: bool, c: &Colors, cx: &App) -> Option<Div> {
    if store.read(cx).chats.session.read_only == Some(true) {
        return None;
    }
    let read = findings.read(cx);
    if read.all_left() {
        let findings = findings.clone();
        let undo = Button::new("findings-undo", "Undo")
            .quiet()
            .round()
            .on_click(move |_, _, cx| findings.update(cx, |w, cx| w.take_back(cx)));
        return Some(box_line(none(1).into(), undo, c));
    }
    let review = read.review.as_ref();
    if let Some(text) = review.and_then(says) {
        let findings = findings.clone();
        let look = Button::new("findings-look", "Look at them")
            .round()
            .on_click(move |_, window, cx| findings.update(cx, |w, cx| w.show(window, cx)));
        return Some(box_line(text, look, c));
    }
    let store = store.clone();
    offers.then(|| {
        let review = Button::new("findings-review", "Review")
            .round()
            .on_click(move |_, _, cx| {
                let (id, text) = (uuid::Uuid::new_v4().to_string(), "/code-review");
                if let Some(msg) = message(text, false, false, id.clone()) {
                    store.update(cx, |s, cx| s.say(&id, text, msg, cx)).detach();
                }
            });
        box_line("A review looks for mistakes in them.".into(), review, c)
    })
}

fn sign(weight: &str, c: &Colors) -> Svg {
    match weight {
        "Serious" => kit::icon(CANCELED_MARK, tokens::ICON_ROW, c.err),
        _ => kit::icon("mark-empty", tokens::ICON_ROW, c.fg_muted),
    }
}

fn mono(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .min_w_0()
        .font_family(tokens::FONT_CODE)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(text.into())
}

impl Findings {
    fn header(&self, one: Option<&Finding>, c: &Colors, cx: &Context<Self>) -> Div {
        let store = self.store.read(cx);
        let cwd = store.chats.session.cwd.clone().unwrap_or_default();
        let here = one.map_or_else(|| "All findings".into(), |f| self.step(f));
        let path = Breadcrumbs::new("findings-path")
            .step(head::title(store), on(cx, |w, _, cx| w.close(cx)))
            .here(here);
        let more = one.map(|f| {
            let mut entries = Vec::new();
            if f.code.is_some() {
                let (me, f) = (cx.weak_entity(), f.clone());
                entries.push(Entry::new("Open the file", "file", move |_, cx| {
                    let _ = me.update(cx, |w, cx| w.open_file(&f, cx));
                }));
            }
            let text = [
                f.summary.as_str(),
                f.failure.as_deref().unwrap_or_default(),
                f.file.as_str(),
            ];
            let text: Vec<&str> = text.into_iter().filter(|t| !t.is_empty()).collect();
            let text = text.join("\n");
            entries.push(Entry::new("Copy", "copy", move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            }));
            menu::more("finding-more", entries)
        });
        let off = !self.can(cx) || self.going.is_some();
        let buttons = match one {
            Some(_) => vec![
                press("finding-leave", "Leave it", pill, off, cx, |w: &mut Self, _, cx| {
                    w.leave(cx);
                }),
                press("finding-fix", "Fix it", filled, off, cx, |w: &mut Self, _, cx| {
                    w.fix(cx)
                }),
            ],
            None if self.waiting().is_empty() => Vec::new(),
            None => vec![press(
                "findings-fix-all",
                "Fix all",
                filled,
                off,
                cx,
                |w: &mut Self, _, cx| {
                    w.fix_all(cx);
                },
            )],
        };
        look::page_head(c)
            .child(kit::icon("folder", tokens::ICON, c.fg_muted).flex_none())
            .child(div().flex_none().child(start::rules::name(&cwd).to_owned()))
            .child(div().flex_none().text_color(c.fg_muted).child("\u{203a}"))
            .child(div().min_w_0().child(path))
            .children(more)
            .child(div().flex_1())
            .children(buttons)
    }

    fn bar(&self, listed: bool, c: &Colors, cx: &Context<Self>) -> Div {
        if listed && self.seeks {
            return search_row("findings-seek-close", &self.field, c, cx, |w, window, cx| {
                w.seeks = false;
                w.field.update(cx, |f, cx| f.set_value("", window, cx));
                cx.notify();
            });
        }
        let me = cx.weak_entity();
        let names = [
            "One at a time".to_owned(),
            format!("All findings {}", self.waiting().len()),
        ];
        let tabs = Choices::pills("findings-views", "Findings", names, Some(usize::from(listed)));
        let tabs = tabs.on_pick(move |i, _, cx| {
            let _ = me.update(cx, |w, cx| match *i {
                0 if w.waiting().is_empty() => {}
                0 => w.go(w.at.clone(), cx),
                _ => w.go_all(cx),
            });
        });
        let seek = listed.then(|| {
            look::round("findings-seek", "search", "Search", cx, |w: &mut Self, window, cx| {
                w.seeks = true;
                w.field.update(cx, |f, cx| f.focus(window, cx));
                cx.notify();
            })
        });
        let close = look::round(
            "findings-close",
            "close",
            "Back to the session",
            cx,
            |w: &mut Self, _, cx| {
                w.close(cx);
            },
        );
        look::bar_row()
            .child(tabs)
            .child(div().flex_1())
            .children(seek)
            .child(close)
    }

    fn failure(&self, c: &Colors) -> Option<Div> {
        (self.failed.clone()).map(|why| kit::error_line(why, c).px_0())
    }

    // What you did with the one before.
    fn left_line(&self, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        self.left.as_ref()?;
        let undo = press(
            "finding-back",
            "Undo",
            |b| b.quiet().round(),
            false,
            cx,
            |w: &mut Self, _, cx| {
                w.take_back(cx);
            },
        );
        Some(box_line("Left as it is".into(), undo, c))
    }

    fn page(&self, f: &Finding, c: &Colors, cx: &Context<Self>) -> Div {
        let code = f.code.as_ref().map(|code| {
            let lines = code.lines.iter().enumerate();
            let lines = lines.map(|(i, line)| code_text(&f.file, line, code.start + i, None, cx));
            div()
                .mt(tokens::SPACE_24)
                .rounded(tokens::R_CONTROL)
                .border_1()
                .border_color(c.border_card)
                .bg(c.background_lane_card)
                .overflow_hidden()
                .child(card_head(&f.file, 0, 0, c).border_b_1().border_color(c.border_card))
                .child(div().py(tokens::SPACE_4).children(lines))
        });
        let failure = f.failure.clone().filter(|t| !t.trim().is_empty());
        let about = div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_6)
            .py(tokens::SPACE_8)
            .text_size(tokens::TEXT_SMALL)
            .text_color(c.fg_muted)
            .child(sign(weight(f), c).flex_none())
            .child(weight(f))
            .child("\u{b7}")
            .child(mono(f.file.clone(), c));
        let body = look::column()
            .children(self.left_line(c, cx))
            .children(self.failure(c))
            .child(look::title(f.summary.clone(), c))
            .child(about)
            .children(failure.map(|t| look::prose(t, c)))
            .children(code);
        let page = div()
            .id("finding")
            .debug_selector(|| "finding".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(body);
        div().flex().flex_col().size_full().child(page)
    }

    fn all(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let missed = self.not_read.then(|| {
            let retry = kit::button("findings-retry", "Retry", c)
                .debug_selector(|| "findings-retry".into())
                .on_click(cx.listener(|w, _, _, cx| w.load(cx)));
            not_read("The findings could not be loaded.", crate::theme::again(cx, retry), c)
        });
        let above = [missed, self.failure(c), self.left_line(c, cx)].into_iter().flatten();
        let top = div().px(tokens::SPACE_16).children(above);
        let page = div().flex().flex_col().size_full().child(top);
        let shown = found(self.waiting(), &self.field.read(cx).value());
        if shown.is_empty() {
            let text = match &self.review {
                _ if self.not_read => return page,
                None if self.read.is_some() => {
                    let lines = kit::loading_lines("findings-loading", 6);
                    return page.child(div().px(tokens::SPACE_16).child(lines));
                }
                Some(r) if !r.findings.is_empty() => "Nothing found",
                review => none(review.as_ref().map_or(0, |r| r.done)),
            };
            return page.child(crate::theme::nothing(text, "", None, c));
        }
        let groups = WEIGHTS.into_iter().filter_map(|name| {
            let own: Vec<&Finding> = shown.iter().filter(|f| weight(f) == name).copied().collect();
            if own.is_empty() {
                return None;
            }
            let open = !self.folded.contains(&name);
            let line = crate::theme::group_line(name, name, own.len(), open, c)
                .debug_selector(move || format!("findings-{}", name.to_lowercase()))
                .mx(tokens::SPACE_8)
                .on_click(cx.listener(move |w, _, _, cx| {
                    match w.folded.iter().position(|f| *f == name) {
                        Some(i) => {
                            w.folded.remove(i);
                        }
                        None => w.folded.push(name),
                    }
                    cx.notify();
                }));
            let rows = own.into_iter().filter(|_| open).map(|f| row(f, c, cx));
            Some(div().flex().flex_col().pb(tokens::SPACE_16).child(line).children(rows))
        });
        let list = div()
            .id("finding-rows")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(groups);
        page.child(list)
    }
}

fn row(f: &Finding, c: &Colors, cx: &Context<Findings>) -> Stateful<Div> {
    let to = key(f);
    look::line(SharedString::from(format!("finding-{to}")), c)
        .h(ROW)
        .cursor_pointer()
        .on_click(cx.listener(move |w, _, _, cx| w.go(Some(to.clone()), cx)))
        .child(sign(weight(f), c).flex_none())
        .child(look::name(f.summary.clone(), c))
        .child(mono(file(f).to_owned(), c).flex_none())
}

impl Render for Findings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        frames::drew("findings", cx);
        let c = Theme::of(cx).c;
        let one = self.one().filter(|_| !self.list);
        let body = match one {
            Some(f) => self.page(f, &c, cx),
            None => self.all(&c, cx),
        };
        div()
            .track_focus(&self.keys)
            .on_key_down(cx.listener(|w, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && !e.keystroke.modifiers.modified() {
                    w.close(cx);
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            .rounded(tokens::R_CARD)
            .bg(c.surf_bg)
            .text_color(c.fg)
            .text_size(tokens::TEXT_BODY)
            .child(self.header(one, &c, cx))
            .child(self.bar(one.is_none(), &c, cx))
            .child(div().flex_1().min_h_0().child(body))
    }
}
