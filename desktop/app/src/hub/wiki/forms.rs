// The windows of the Library: a new page, a new fact, other words for one, and a question about it. What is typed is kept
// when a window closes, and Escape gives it up.
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::text;
use serde_json::json;
use tilework_gpui::{Button, Modal, Prop, SearchMenu};

use super::never_store::never_store;
use super::rules::{self, PAGES, SECTION_ORDER, page_of, page_title};
use super::{View, Wiki};
use crate::hub::pair::{WINDOW_W, name_field, quiet, words_field};
use crate::hub::rows::{key, written};
use crate::hub::undo::Change;
use crate::theme::menu::Entry;
use crate::theme::{Theme, tokens};
use crate::time::now_ms;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Form {
    Page,
    // A new fact on the open page.
    Fact,
    // Other words for a fact, and for one that waits, by row key.
    Change(String),
    Approve(String),
    Ask,
}

impl Wiki {
    pub fn start(&mut self, form: Form, window: &mut Window, cx: &mut Context<Self>) {
        self.stash(cx);
        self.desk.close();
        let of = self.page_key();
        match &form {
            Form::Page => {
                self.section = PAGES.into();
                self.new_page.fill("wiki:page".into(), "", window, cx);
                self.first_fact.fill("wiki:page:fact".into(), "", window, cx);
                self.new_page.input.update(cx, |i, cx| i.focus(window, cx));
            }
            Form::Fact => {
                self.draft.fill(format!("{of}:claim"), "", window, cx);
                self.draft.input.update(cx, |i, cx| i.focus(window, cx));
            }
            Form::Change(k) | Form::Approve(k) => {
                let Some(f) = self.desk.find(k, cx) else { return };
                self.desk.start_edit(&f, window, cx);
            }
            Form::Ask => {
                self.ask.fill(format!("{of}:ask"), "", window, cx);
                self.ask.input.update(cx, |i, cx| i.focus(window, cx));
            }
        }
        self.form = Some(form);
        cx.notify();
    }

    // Closes the window and keeps its words.
    pub fn close_form(&mut self, cx: &mut Context<Self>) {
        self.stash(cx);
        self.desk.close();
        self.form = None;
        cx.notify();
    }

    fn sent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn send_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.form {
            Some(Form::Page) => self.create_page(window, cx),
            Some(Form::Fact) => self.add_fact(window, cx),
            Some(Form::Change(_)) => self.save_words(true, window, cx),
            Some(Form::Approve(_)) => self.approve_words(window, cx),
            Some(Form::Ask) => self.send_ask(cx),
            None => {}
        }
    }

    // What may not be stored is said, and the words stay in the field.
    fn stores(&mut self, words: &str, cx: &mut Context<Self>) -> bool {
        let kind = never_store(words);
        if let Some(kind) = kind {
            self.say(format!("Not saved: it contains {kind}"), Vec::new(), cx);
        }
        kind.is_none()
    }

    pub fn create_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.new_page.text(cx).trim().to_string();
        let words = self.first_fact.text(cx).trim().to_string();
        if self.form != Some(Form::Page) || title.is_empty() || !self.stores(&words, cx) {
            return;
        }
        self.new_page.clear(window, cx);
        self.first_fact.clear(window, cx);
        let sort = rules::next_sort(&rules::sections(self.rows("pages", cx)));
        let mut page = rules::new_page(uuid::Uuid::new_v4().to_string(), &title, sort, "work", now_ms());
        page.insert("section".into(), json!(self.section));
        let id = text(&page, "id").to_string();
        self.write("pages", &page, json!({}), cx);
        if !words.is_empty() {
            let fact = Self::told(&words, &id, "work");
            self.write("facts", &fact, json!({}), cx);
        }
        self.sent(window, cx);
        self.open(&id, window, cx);
    }

    // A fact you write yourself needs no other yes.
    fn told(words: &str, page: &str, profile: &str) -> hubstore::sync::Row {
        let mut fact = rules::new_fact(uuid::Uuid::new_v4().to_string(), words, Some(page), profile, now_ms());
        fact.insert("state".into(), json!("live"));
        fact
    }

    fn add_fact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let View::Page(id) = self.view.clone() else { return };
        let Some(page) = self.page(&id, cx) else { return };
        let words = self.draft.text(cx).trim().to_string();
        if words.is_empty() || !self.stores(&words, cx) {
            return;
        }
        self.draft.clear(window, cx);
        let fact = Self::told(&words, &id, text(&page, "profile"));
        self.act(cx, |d, cx| {
            d.run(vec![Change::added("facts", fact, json!({}))], "Added", cx);
        });
        self.sent(window, cx);
    }

    fn save_words(&mut self, sure: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.desk.save_edit(sure, window, cx) {
            self.sent(window, cx);
        }
        cx.notify();
    }

    fn approve_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.away(cx) {
            return;
        }
        let Some(Form::Approve(k)) = self.form.clone() else {
            return;
        };
        let Some(f) = self.desk.find(&k, cx) else { return };
        let next = self.after(std::slice::from_ref(&f), cx);
        if let Some(f) = self.desk.approve_edit(window, cx) {
            self.show_answer(f, true, next, cx);
            self.sent(window, cx);
        }
        cx.notify();
    }

    fn sections_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let me = cx.weak_entity();
        let entries = self.kinds(cx).into_iter().map(|name| {
            let (me, to) = (me.clone(), name.clone());
            Entry::toggle(name.clone(), name == self.section, move |_, cx| {
                let _ = me.update(cx, |w, cx| {
                    w.section.clone_from(&to);
                    w.section_open = false;
                    cx.notify();
                });
            })
        });
        let prop = Prop::new("wiki-new-section", self.section.clone()).icon("book");
        SearchMenu::new("wiki-new-section-menu", prop, entries.collect::<Vec<_>>())
            .placeholder("Where it belongs")
            .open(self.section_open)
            .on_open_change(move |open, _, cx| {
                let open = *open;
                let _ = me.update(cx, |w, cx| {
                    w.section_open = open;
                    cx.notify();
                });
            })
    }

    // The sections a page can be in.
    pub fn kinds(&self, cx: &App) -> Vec<String> {
        let mut out: Vec<String> = SECTION_ORDER.map(str::to_owned).into();
        for (name, _) in rules::sections(self.rows("pages", cx)) {
            if !out.contains(&name) {
                out.push(name);
            }
        }
        if !out.iter().any(|n| n == PAGES) {
            out.push(PAGES.into());
        }
        out
    }

    pub fn form_el(&self, cx: &mut Context<Self>) -> Option<Modal> {
        let c = Theme::of(cx).c;
        let form = self.form.as_ref()?;
        let close = cx.listener(|w, _: &ClickEvent, window, cx| {
            w.close_form(cx);
            w.focus.focus(window, cx);
        });
        let send = |id: &'static str, label: &'static str, off: bool| {
            Button::new(id, label)
                .primary()
                .round()
                .disabled(off)
                .on_click(cx.listener(|w, _, window, cx| w.send_form(window, cx)))
        };
        let page_name = |id: Option<&str>| {
            let page = id.and_then(|id| self.page(id, cx));
            page.map(|p| quiet(format!("On the page {}", page_title(&p)), &c))
        };
        let body = div().flex().flex_col().gap(tokens::SPACE_8);
        let modal = |title: &'static str| Modal::new("wiki-window", title, close).width(WINDOW_W);
        Some(match form {
            Form::Page => modal("New page")
                .focus(&self.new_page.input.focus_handle(cx))
                .child(
                    body.child(name_field(&self.new_page.input))
                        .child(words_field(&self.first_fact.input))
                        .child(div().flex().pt(tokens::SPACE_8).child(self.sections_menu(cx))),
                )
                .button(send(
                    "wiki-page-make",
                    "Make the page",
                    self.new_page.text(cx).trim().is_empty(),
                )),
            Form::Fact => {
                let on = match &self.view {
                    View::Page(id) => page_name(Some(id)),
                    _ => None,
                };
                modal("Add a fact")
                    .focus(&self.draft.input.focus_handle(cx))
                    .child(body.child(words_field(&self.draft.input)).children(on))
                    .button(send("wiki-fact-add", "Add it", self.draft.text(cx).trim().is_empty()))
            }
            Form::Change(k) | Form::Approve(k) => {
                let waits = matches!(form, Form::Approve(_));
                let (f, row) = self.desk.edited(cx).filter(|(f, _)| key(f) == *k)?;
                let empty = self.desk.edit.text(cx).trim().is_empty();
                let settle = cx.listener(|w, pick, window, cx| w.act(cx, |d, cx| d.settle(*pick, window, cx)));
                let from = written(&f, "text", now_ms());
                let line = self.desk.edit.line("claim-line", &row, &from, settle, &c, cx);
                let typed = self.desk.edit.typed(&row, cx);
                let under = if waits {
                    page_name(page_of(&f))
                } else {
                    let old = typed.then(|| quiet(format!("In place of: {row}"), &c));
                    let help = quiet("Not sure? Then every session hears that both are said", &c);
                    Some(div().flex().flex_col().children(old).child(help))
                };
                let title = if waits {
                    "Change it before you approve"
                } else {
                    "Change the fact"
                };
                let modal = modal(title).focus(&self.desk.edit.input.focus_handle(cx)).child(
                    body.child(words_field(&self.desk.edit.input))
                        .children(line)
                        .children(under),
                );
                if waits {
                    modal.button(send("wiki-change-approve", "Approve", empty || self.away(cx)))
                } else {
                    let unsure = Button::new("wiki-unsure", "Not sure")
                        .round()
                        .disabled(empty)
                        .on_click(cx.listener(|w, _, window, cx| w.save_words(false, window, cx)));
                    modal.button(unsure).button(send("wiki-change-save", "Save", empty))
                }
            }
            Form::Ask => {
                let title = if matches!(self.view, View::Page(_)) {
                    "Ask about this"
                } else {
                    "Ask the Library"
                };
                let off = self.sending.is_some() || self.ask.text(cx).trim().is_empty();
                modal(title)
                    .focus(&self.ask.input.focus_handle(cx))
                    .child(
                        div()
                            .mx(-tokens::SPACE_12)
                            .text_size(tokens::TEXT_READING)
                            .child(Input::new(&self.ask.input).appearance(false)),
                    )
                    .button(send("wiki-ask", "Ask", off))
            }
        })
    }

    // What stands under a fact that is not settled.
    pub fn contested(f: &hubstore::sync::Row) -> Option<String> {
        rules::contest_of(f).map(|by| match by.note.as_str() {
            "" => format!("Not settled, says {}", by.by),
            note => format!("Not settled. {}: {note}", crate::format::capital(&by.by)),
        })
    }
}
