// One folder beside the list of the Memory page: its rules and its memory files, then one file with its text and Edit.
// The files are read when the folder shows and after an edit. The last edit can be undone.
use gpui_kit::component::input::{Escape, InputEvent, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};

use super::groups::name_of;
use super::marks::{Mark, is_index, mark_line, mark_of, title_of, where_of};
use crate::chat::markdown;
use crate::held::{ELSEWHERE, Field, Pick};
use crate::hub::Hub;
use crate::hub::look;
use crate::hub::pair::{foot, quiet};
use crate::hub::wiki::never_store::never_store;
use crate::net::{Forgotten, MemoryFile};
use crate::page_text::PageText;
use crate::shell::history::{PageScroll, Top};
use crate::sidebar::is_personal;
use crate::theme::Colors;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Theme, keys, kit, tokens};
use crate::time::now_ms;
use tilework_gpui::Breadcrumbs;

actions!(memory_folder, [Back]);

const CONTEXT: &str = "MemoryFolder";

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Back, Some(CONTEXT))]);
}

pub enum Done {
    // The list takes the keys back.
    Left,
    // A file changed, so the page's list may too.
    Wrote,
    // Add a rule was pressed.
    Rule,
}

// What Undo puts back.
#[derive(Clone)]
enum Was {
    Text(String),
    File(Forgotten),
}

#[derive(Clone)]
pub struct Undo {
    folder: String,
    path: String,
    was: Was,
}

#[derive(Default)]
struct Note {
    text: String,
    failed: bool,
    undo: Option<Undo>,
}

// The file with one more line, as `appendRule` on the phone.
pub fn append_rule(text: &str, rule: &str) -> String {
    let line = rule.split_whitespace().collect::<Vec<_>>().join(" ");
    let head = if text.is_empty() || text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    };
    format!("{head}- {line}\n")
}

pub struct FolderPage {
    hub: Entity<Hub>,
    pub focus: FocusHandle,
    // The open folder, "" for none.
    folder: String,
    personal: bool,
    files: Option<Vec<MemoryFile>>,
    // Counts the reads, so an answer for a folder that was left is dropped.
    read: u64,
    error: Option<String>,
    // The open file, by its path.
    file: Option<String>,
    text: Field<TextareaState>,
    editing: bool,
    // A save, Forget or Undo is on its way.
    busy: bool,
    note: Option<Note>,
    pub scroll: PageScroll,
    _subs: [Subscription; 2],
}

impl EventEmitter<Done> for FolderPage {}

impl FolderPage {
    pub fn new(hub: Entity<Hub>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| TextareaState::new(window, cx).auto_grow(6, 24));
        Self {
            _subs: [
                // The marks compare the files with the memories.
                cx.observe(&hub, |f, _, cx| {
                    if f.is_open() {
                        cx.notify();
                    }
                }),
                cx.subscribe(&text, |f, _, ev: &InputEvent, cx| match ev {
                    InputEvent::Blur if f.editing => f.text.stash(cx),
                    // Save shows whether there is something to save, and the failure was about the text before.
                    InputEvent::Change => {
                        f.note = f.note.take().filter(|n| !n.failed);
                        cx.notify();
                    }
                    _ => {}
                }),
            ],
            hub,
            focus: cx.focus_handle(),
            folder: String::new(),
            personal: false,
            files: None,
            read: 0,
            error: None,
            file: None,
            text: Field::new(text),
            editing: false,
            busy: false,
            note: None,
            scroll: PageScroll::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        !self.folder.is_empty()
    }

    pub fn path(&self) -> &str {
        &self.folder
    }

    pub fn open(&mut self, folder: &str, cx: &mut Context<Self>) {
        self.stash(cx);
        self.editing = false;
        folder.clone_into(&mut self.folder);
        self.files = None;
        self.file = None;
        self.note = None;
        self.scroll.put(folder, Top::default());
        self.load(cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.stash(cx);
        self.editing = false;
        self.folder.clear();
        self.file = None;
        cx.notify();
    }

    pub fn stash(&self, cx: &mut App) {
        if self.editing {
            self.text.stash(cx);
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.read += 1;
        self.error = None;
        let (read, folder, api) = (self.read, self.folder.clone(), self.hub.read(cx).api());
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move {
                    let files = api.memory_files(&folder)?;
                    Ok::<_, String>((files, is_personal(&folder, &api.personal_root())))
                })
                .await;
            let _ = this.update(cx, |f, cx| {
                if f.read != read {
                    return;
                }
                match got {
                    Ok((files, personal)) => {
                        f.files = Some(files);
                        f.personal = personal;
                    }
                    Err(e) => f.error = Some(format!("Could not load the files: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn shown(&self) -> Option<&MemoryFile> {
        let path = self.file.as_ref()?;
        self.files.as_ref()?.iter().find(|f| f.path == *path)
    }

    fn title(&self, f: &MemoryFile) -> String {
        title_of(f, &self.folder, self.files.as_deref().unwrap_or_default())
    }

    // Back to the folder, with what was typed kept.
    pub fn leave_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stash(cx);
        self.editing = false;
        self.file = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    // Forget, for a memory file. Its Undo puts the file back.
    pub fn more_el(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let f = self.shown()?;
        if !f.editable || f.rules || is_index(&f.path) || self.editing || self.busy {
            return None;
        }
        let me = cx.entity();
        let forget = Entry::new("Forget", "trash", move |_, cx| me.update(cx, |p, cx| p.forget(cx))).danger();
        Some(menu::more("memory-file-more", vec![forget]).into_any_element())
    }

    fn mark(&self, f: &MemoryFile, cx: &App) -> Option<Mark> {
        let profile = if self.personal { "personal" } else { "work" };
        mark_of(f, self.hub.read(cx).rows("facts"), profile, now_ms())
    }

    // Out of the edit, then the file, then back to the list.
    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing {
            self.text.clear(window, cx);
            self.editing = false;
        } else if self.file.take().is_none() {
            return cx.emit(Done::Left);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn start_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = self.shown().cloned() else { return };
        self.editing = true;
        self.text.fill(format!("memory-file:{}", f.path), &f.text, window, cx);
        self.text.input.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    fn say(&mut self, text: impl Into<String>, undo: Option<Undo>, cx: &mut Context<Self>) {
        self.note = Some(Note {
            text: text.into(),
            failed: false,
            undo,
        });
        cx.notify();
    }

    fn fail(&mut self, text: String, cx: &mut Context<Self>) {
        self.note = Some(Note {
            text,
            failed: true,
            undo: None,
        });
        cx.notify();
    }

    // Saves the typed text, unless an agent changed the file since it was read: then the line under the field asks.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = self.shown().cloned() else { return };
        let typed = self.text.text(cx);
        if let Some(kind) = never_store(&typed).filter(|_| !f.rules) {
            return self.fail(format!("Not saved: it contains {kind}"), cx);
        }
        if self.busy || typed.trim().is_empty() || !self.text.may_save(&f.text, cx) {
            return cx.notify();
        }
        self.busy = true;
        let (folder, api) = (self.folder.clone(), self.hub.read(cx).api());
        let undo = Undo {
            folder: folder.clone(),
            path: f.path.clone(),
            was: Was::Text(String::new()),
        };
        cx.spawn_in(window, async move |this, cx| {
            let got = cx
                .background_spawn(async move {
                    let files = api.memory_files(&folder)?;
                    let now = files.iter().find(|x| x.path == f.path);
                    if now.is_none_or(|x| x.text != f.text) {
                        return Ok(Err(files));
                    }
                    api.memory_save(&folder, &f.path, &typed).map(Ok)
                })
                .await;
            let _ = this.update_in(cx, |p, window, cx| {
                p.busy = false;
                match got {
                    Ok(Ok(was)) => {
                        // Typing went on, or another file is open: that text stays.
                        if p.editing && p.file.as_deref() == Some(undo.path.as_str()) {
                            p.text.clear(window, cx);
                            p.editing = false;
                            p.focus.focus(window, cx);
                        }
                        let undo = Undo {
                            was: Was::Text(was),
                            ..undo
                        };
                        p.say("Saved", Some(undo), cx);
                        p.wrote(cx);
                    }
                    Ok(Err(files)) if p.folder == undo.folder => {
                        p.files = Some(files);
                        p.fail("Not saved: the file changed since it was opened".into(), cx);
                    }
                    Ok(Err(_)) => p.fail("Not saved: the file changed since it was opened".into(), cx),
                    Err(e) => p.fail(format!("Not saved: {e}"), cx),
                }
            });
        })
        .detach();
        cx.notify();
    }

    // Puts a rule at the end of the folder's own file, and gives what its Undo needs.
    pub fn add_rule(&mut self, folder: String, rule: String, cx: &mut Context<Self>) -> Task<Result<Undo, String>> {
        let api = self.hub.read(cx).api();
        cx.background_spawn(async move {
            let files = api.memory_files(&folder)?;
            let file = files.iter().find(|f| f.rules && f.editable);
            let file = file.ok_or("this folder has no file for its rules")?;
            let was = api.memory_save(&folder, &file.path, &append_rule(&file.text, &rule))?;
            Ok(Undo {
                path: file.path.clone(),
                folder,
                was: Was::Text(was),
            })
        })
    }

    pub fn added(&mut self, undo: Undo, cx: &mut Context<Self>) {
        self.say("Rule added", Some(undo), cx);
        self.wrote(cx);
    }

    fn wrote(&mut self, cx: &mut Context<Self>) {
        if self.is_open() {
            self.load(cx);
        }
        cx.emit(Done::Wrote);
    }

    fn forget(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.shown().map(|f| f.path.clone()).filter(|_| !self.busy) else {
            return;
        };
        self.busy = true;
        let (folder, api) = (self.folder.clone(), self.hub.read(cx).api());
        cx.spawn(async move |this, cx| {
            let (at, file) = (folder.clone(), path.clone());
            let got = cx.background_spawn(async move { api.memory_remove(&at, &file) }).await;
            let _ = this.update(cx, |p, cx| {
                p.busy = false;
                match got {
                    Ok(was) => {
                        if p.file.as_ref() == Some(&path) {
                            p.file = None;
                        }
                        let undo = Undo {
                            folder,
                            path,
                            was: Was::File(was),
                        };
                        p.say("File forgotten", Some(undo), cx);
                        p.wrote(cx);
                    }
                    Err(e) => p.fail(format!("Not forgotten: {e}"), cx),
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(u) = self.note.take_if(|n| n.undo.is_some()).and_then(|n| n.undo) else {
            return;
        };
        self.busy = true;
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move {
                    match &u.was {
                        Was::Text(t) => api.memory_save(&u.folder, &u.path, t).map(|_| ()),
                        Was::File(f) => api.memory_restore(&u.folder, &u.path, f),
                    }
                })
                .await;
            let _ = this.update(cx, |p, cx| {
                p.busy = false;
                match got {
                    Ok(()) => p.wrote(cx),
                    Err(e) => p.fail(format!("Not undone: {e}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn row_el(&self, f: &MemoryFile, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let path = f.path.clone();
        let row = look::tall(SharedString::from(format!("memory-file-{path}")), &c)
            .cursor_pointer()
            .child(look::prose(self.title(f), &c).flex_1().min_w_0())
            .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted));
        kit::stop(row, &c, cx)
            .on_click(cx.listener(move |p, _, window, cx| {
                p.file = Some(path.clone());
                p.focus.focus(window, cx);
                cx.notify();
            }))
            .into_any_element()
    }

    fn files_el(&self, files: &[MemoryFile], cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let page = div()
            .flex()
            .flex_col()
            .child(look::title(name_of(&self.folder).to_owned(), &c))
            .child(quiet("Only sessions in this folder are told this", &c).pt(tokens::SPACE_4));
        if files.is_empty() {
            return page.child(quiet("It has no rules or memory files", &c).pt(tokens::SPACE_24));
        }
        let (memory, rules): (Vec<&MemoryFile>, Vec<&MemoryFile>) =
            files.iter().partition(|f| f.path.contains("/memory/") && !f.rules);
        let mut group = |page: Div, name: &'static str, files: Vec<&MemoryFile>| {
            if files.is_empty() {
                return page;
            }
            page.child(look::sect(name, "", &c))
                .children(files.into_iter().map(|f| self.row_el(f, cx)))
        };
        let page = group(page, "Rules", rules);
        group(page, "Memory files", memory)
    }

    fn file_el(&self, f: &MemoryFile, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let page = div().flex().flex_col().child(look::title(self.title(f), &c));
        if self.editing {
            let off = self.busy || self.text.text(cx).trim().is_empty();
            let failed = self.note.as_ref().is_some_and(|n| n.failed);
            let label = if failed { "Retry" } else { "Save" };
            let row = f.text.clone();
            let settle = cx.listener(move |p, pick: &Pick, window, cx| {
                p.text.settle(&row, *pick, window, cx);
                p.note = None;
                cx.notify();
            });
            let line = self.text.line("memory-file-line", &f.text, ELSEWHERE, settle, &c, cx);
            return page
                .child(div().pt(tokens::SPACE_16).child(Textarea::new(&self.text.input)))
                .children(line.map(|l| l.pt(tokens::SPACE_8)))
                .child(foot([
                    press(
                        "memory-file-save",
                        label,
                        filled,
                        off,
                        cx,
                        |p: &mut Self, window, cx| {
                            p.save(window, cx);
                        },
                    ),
                    press(
                        "memory-file-cancel",
                        "Cancel",
                        pill,
                        false,
                        cx,
                        |p: &mut Self, window, cx| {
                            p.back(window, cx);
                        },
                    ),
                ]));
        }
        let mark = self.mark(f, cx).map(|m| quiet(mark_line(&m, f.at, now_ms()), &c));
        let page = page.children(mark.map(|m| m.pt(tokens::SPACE_4)));
        let page = if f.text.trim().is_empty() {
            page.child(quiet("This file is empty", &c).pt(tokens::SPACE_16))
        } else {
            let text = markdown(&format!("memory-text-{}", f.path), &f.text);
            page.child(div().pt(tokens::SPACE_16).child(text))
        };
        page.children((f.editable && !self.busy).then(|| {
            foot([press(
                "memory-file-edit",
                "Edit",
                pill,
                false,
                cx,
                |p: &mut Self, window, cx| {
                    p.start_edit(window, cx);
                },
            )])
        }))
    }

    fn head_el(&mut self, file: Option<&MemoryFile>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let name = name_of(&self.folder).to_owned();
        let Some(file) = file else {
            return look::head("folder", name, &c);
        };
        let leave = on(cx, |p: &mut Self, window, cx| p.leave_file(window, cx));
        let path = Breadcrumbs::new("memory-path").step(name, leave).here(self.title(file));
        look::page_head(&c)
            .child(kit::icon("folder", tokens::ICON, c.fg_muted))
            .child(div().flex_1().min_w_0().child(path))
            .children(self.more_el(cx))
    }

    fn note_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let note = self.note.as_ref()?;
        let undo = note.undo.as_ref().map(|_| {
            kit::action("memory-file-undo", "Undo", "history", c).on_click(cx.listener(|p, _, _, cx| p.undo(cx)))
        });
        let close = kit::icon_button("memory-file-note", "Close", "close", c).on_click(cx.listener(|p, _, _, cx| {
            p.note = None;
            cx.notify();
        }));
        let tone = if note.failed { c.err } else { c.fg_strong };
        let end = undo.into_iter().chain([close]).collect();
        Some(kit::note(note.text.clone(), tone, end, c))
    }

    // What a chat reads of the open folder.
    pub fn page_text(&self) -> PageText {
        let page = PageText::new("Memory").on(&self.folder);
        let file = |f: &MemoryFile| [f.name.as_str(), f.description.as_str(), f.path.as_str()].join(" | ");
        match self.shown() {
            Some(f) => page.on(&f.name).fact("File", &f.path).fact("Text", &f.text),
            None => page.list("Files", self.files.iter().flatten().map(file)),
        }
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        if !self.is_open() {
            return Value::Null;
        }
        let files = self.files.iter().flatten();
        let file = |f: &MemoryFile| {
            json!({
                "name": f.name, "where": where_of(f, &self.folder), "editable": f.editable,
                "mark": self.mark(f, cx).map(|m| m.name),
            })
        };
        json!({
            "path": self.folder,
            "files": files.map(file).collect::<Vec<_>>(),
            "loaded": self.files.is_some(),
            "error": self.error,
            "file": self.shown().map(|f| json!({ "name": f.name, "text": f.text })),
            "editing": self.editing,
            "note": self.note.as_ref().map(|n| &n.text),
            "undo": self.note.as_ref().is_some_and(|n| n.undo.is_some()),
        })
    }
}

impl Render for FolderPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let file = self.shown().cloned();
        let mut column = look::column().pt(tokens::SPACE_24);
        if let Some(why) = self.error.clone() {
            let retry = kit::button("memory-files-retry", "Retry", &c).on_click(cx.listener(|p, _, _, cx| p.load(cx)));
            column = column.child(crate::theme::failed(cx, why, Some(retry), &c));
        }
        let adds = file.is_none() && self.files.iter().flatten().any(|f| f.rules && f.editable);
        let add = adds.then(|| {
            foot([press(
                "memory-rule-add",
                "Add a rule",
                pill,
                false,
                cx,
                |_: &mut Self, _, cx| {
                    cx.emit(Done::Rule);
                },
            )])
        });
        column = match (&file, &self.files) {
            (Some(f), _) => column.child(self.file_el(f, cx)),
            (None, Some(files)) => column.child(self.files_el(files, cx)).children(add),
            (None, None) if self.error.is_none() => column.child(kit::loading_lines("memory-files", 4)),
            _ => column,
        };
        let head = self.head_el(file.as_ref(), cx);
        // The folder and each file open at their top.
        let name = self.file.as_ref().unwrap_or(&self.folder);
        let id = SharedString::from(format!("memory-at-{name}"));
        let scroll = self.scroll.show(name, self.files.is_some());
        let page = kit::page(id, column).track_scroll(scroll);
        keys::over(div().id("memory-folder"), CONTEXT, Some(scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(|p, _: &Back, window, cx| p.back(window, cx)))
            .on_action(cx.listener(|p, _: &Escape, window, cx| p.back(window, cx)))
            .relative()
            .size_full()
            .child(kit::noted(
                look::page().child(head).child(div().flex_1().min_h_0().child(page)),
                self.note_el(&c, cx),
            ))
    }
}
