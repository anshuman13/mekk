// The summary of a meeting. A press on a sentence, or Enter on it, opens a small menu: pin it, make it a task, copy it.
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::super::rules::{actions_of, pins_of};
use super::super::{Meetings, deeds};
use super::rules::{Block, Kind, blocks, fold_at};
use crate::hub::rows::key;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, tokens};
use crate::time::now_ms;

const SUMMARY: &str = "Summary";

// The sentence whose menu is open.
pub struct Saying {
    pub words: String,
    menu: Entity<PopupMenu>,
    at: Point<Pixels>,
    _closed: Subscription,
}

// The pin of these words, also when the summary was made again since.
pub fn pin_of(actions: &[Row], words: &str) -> Option<Row> {
    let same = |r: &Row| text(r, "text").trim() == words || text(r, "title").trim() == words;
    pins_of(actions).into_iter().find(same)
}

impl Meetings {
    pub(super) fn say_menu(&self, m: &Row, words: &str, cx: &Context<Self>) -> Vec<Entry> {
        let pinned = pin_of(&actions_of(self.items(cx), m), words);
        let (of, said) = (m.clone(), words.to_string());
        let pin = match pinned {
            Some(pin) => self.entry("Unpin", "pin", move |p, _, cx| p.run(deeds::unpin(&pin), cx), cx),
            None => self.entry(
                "Keep it at the top",
                "pin",
                move |p, _, cx| p.run(deeds::pin(&said, &of, now_ms()), cx),
                cx,
            ),
        };
        let (of, said) = (m.clone(), words.to_string());
        let task = move |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            p.run(deeds::make_task(&said, &of, now_ms()), cx);
        };
        let said = words.to_string();
        vec![
            pin,
            self.entry("Make a task", "add", task, cx),
            self.entry("Copy", "copy", move |p, _, cx| p.copy(said.clone(), "Sentence", cx), cx),
        ]
    }

    pub(super) fn open_saying(
        &mut self,
        m: &Row,
        words: String,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entries = self.say_menu(m, &words, cx);
        let back = window.focused(cx);
        let menu = PopupMenu::build(window, cx, |menu, window, cx| {
            let menu = back.into_iter().fold(menu, PopupMenu::action_context);
            menu::fill(menu, &entries, window, cx)
        });
        menu.focus_handle(cx).focus(window, cx);
        let closed = cx.subscribe(&menu, |p: &mut Self, _, _: &DismissEvent, cx| {
            p.after.saying = None;
            cx.notify();
        });
        self.after.saying = Some(Saying {
            words,
            menu,
            at,
            _closed: closed,
        });
        cx.notify();
    }

    pub(in crate::hub::meetings) fn saying_el(&self) -> Option<AnyElement> {
        let s = self.after.saying.as_ref()?;
        let menu = anchored()
            .position(s.at)
            .snap_to_window_with_margin(tokens::SPACE_8)
            .child(div().occlude().child(s.menu.clone()));
        Some(deferred(menu).with_priority(1).into_any_element())
    }

    pub(super) fn summary_text(&self, m: &Row, window: &Window, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let all = blocks(text(m, "summary"));
        let fold = fold_at(&all).filter(|_| !self.opened.contains(SUMMARY));
        let shown = fold.unwrap_or(all.len());
        let mut lines = Vec::new();
        for (i, b) in all.into_iter().take(shown).enumerate() {
            let kind = b.kind;
            let words = self.block_el(m, i, b, window, cx);
            lines.push(match kind {
                Kind::Heading => div()
                    .pt(tokens::SPACE_4)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(words),
                Kind::Text => div().child(words),
                Kind::Bullet => div()
                    .flex()
                    .gap(tokens::SPACE_8)
                    .child(div().flex_none().text_color(c.fg_muted).child("\u{2022}"))
                    .child(div().flex_1().min_w_0().child(words)),
            });
        }
        let more = fold.map(|_| {
            let all: crate::theme::press::Look = tilework_gpui::Button::quiet;
            let button = crate::theme::press::press("summary-all", "Show all", all, false, cx, |p, _, cx| {
                p.opened.insert(SUMMARY.into());
                cx.notify();
            });
            div().flex().child(button)
        });
        div()
            .debug_selector(|| "after-summary".into())
            .flex()
            .flex_col()
            .gap(tokens::SPACE_6)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING)
            .text_color(c.fg)
            .children(lines)
            .children(more)
    }

    // One block with its bold words. The sentence with the keys or with the menu has a ground.
    fn block_el(&self, m: &Row, i: usize, b: Block, window: &Window, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let said: Vec<String> = b.sentences.iter().map(|r| b.text[r.clone()].to_string()).collect();
        let mut stops = Vec::new();
        let mut on = None;
        for (j, words) in said.iter().enumerate() {
            let stop = self.sentence_stop(&key(m), i, j, cx);
            let open = self.after.saying.as_ref().is_some_and(|s| s.words == *words);
            if open || stop.is_focused(window) {
                on = Some(b.sentences[j].clone());
            }
            let (of, words) = (m.clone(), words.clone());
            // Tab reaches it. It has no size, so a click never lands on it.
            stops.push(
                div()
                    .id(("sentence", i * 1000 + j))
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .size(px(1.))
                    .role(Role::Button)
                    .aria_label(words.clone())
                    .track_focus(&stop)
                    .on_click(cx.listener(move |p, e: &ClickEvent, window, cx| {
                        p.open_saying(&of, words.clone(), e.position(), window, cx);
                    })),
            );
        }
        let strong = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };
        let ground = HighlightStyle {
            background_color: Some(c.accent_soft),
            ..Default::default()
        };
        let bold: Vec<_> = b.bold.into_iter().map(|r| (r, strong)).collect();
        let marks: Vec<_> = combine_highlights(bold, on.map(|r| (r, ground))).collect();
        let styled = StyledText::new(b.text).with_highlights(marks);
        let (of, page) = (m.clone(), cx.weak_entity());
        let words = InteractiveText::new(("summary-block", i), styled).on_click(b.sentences, move |j, window, cx| {
            let (words, at) = (said[j].clone(), window.mouse_position());
            let _ = page.update(cx, |p, cx| p.open_saying(&of, words, at, window, cx));
        });
        div()
            .relative()
            .debug_selector(|| format!("summary-block-{i}"))
            .cursor_pointer()
            .child(words)
            .children(stops)
    }

    fn sentence_stop(&self, k: &str, i: usize, j: usize, cx: &App) -> FocusHandle {
        let mut stops = self.after.stops.borrow_mut();
        let new = || cx.focus_handle().tab_stop(true);
        stops.entry((k.to_string(), i, j)).or_insert_with(new).clone()
    }
}
