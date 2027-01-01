// Which files of a change show: only those of one language, without the ones you hid, and which of them show their name
// only. It changes nothing but what you see: a file that does not show is still committed, and was not read.
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Filter, FilterBar, IconButton, SearchMenu};

use crate::theme::menu::Entry;
use crate::theme::{Colors, tokens};
use crate::workspace::editor::lang_name;

// What a press does to it.
#[derive(Clone, Debug)]
pub enum Sifts {
    Lang(Option<&'static str>),
    Hide(String),
    ShowHidden,
    // Shows the name only, or the lines again.
    Fold(String),
    FoldAll(Vec<String>),
    UnfoldAll,
}

pub type Sifting = Rc<dyn Fn(Sifts, &mut App)>;

#[derive(Default)]
pub struct Sift {
    lang: Option<&'static str>,
    hidden: HashSet<String>,
    folded: HashSet<String>,
}

fn files_text(n: usize) -> String {
    if n == 1 { "1 file".into() } else { format!("{n} files") }
}

pub fn hide_entry(path: &str, act: &Sifting) -> Entry {
    let (act, path) = (act.clone(), path.to_owned());
    Entry::new("Hide this file", "eye-closed", move |_, cx| {
        act(Sifts::Hide(path.clone()), cx);
    })
}

impl Sift {
    // Only one language shows.
    pub fn picks(&self) -> bool {
        self.lang.is_some()
    }

    fn speaks(&self, path: &str) -> bool {
        self.lang.is_none_or(|lang| lang_name(path) == lang)
    }

    pub fn shows(&self, path: &str) -> bool {
        self.speaks(path) && !self.hidden.contains(path)
    }

    pub fn folds(&self, path: &str) -> bool {
        self.folded.contains(path)
    }

    pub fn take(&mut self, sifts: Sifts) {
        match sifts {
            Sifts::Lang(lang) => self.lang = lang,
            Sifts::Hide(path) => {
                self.hidden.insert(path);
            }
            Sifts::ShowHidden => self.hidden.clear(),
            Sifts::Fold(path) => {
                if !self.folded.remove(&path) {
                    self.folded.insert(path);
                }
            }
            Sifts::FoldAll(paths) => self.folded = paths.into_iter().collect(),
            Sifts::UnfoldAll => self.folded.clear(),
        }
    }

    // Somebody asked for this file, so it shows with its lines.
    pub fn reveal(&mut self, path: &str) {
        self.hidden.remove(path);
        self.folded.remove(path);
        if !self.speaks(path) {
            self.lang = None;
        }
    }

    // "4 files", and "2 of 4 files" while only one language shows.
    pub fn count_text(&self, paths: &[String]) -> String {
        let all = files_text(paths.len());
        if self.lang.is_none() {
            return all;
        }
        format!("{} of {all}", paths.iter().filter(|p| self.shows(p)).count())
    }

    // The hidden ones that would show otherwise.
    fn hidden_in(&self, paths: &[String]) -> usize {
        let hidden = |p: &&String| self.hidden.contains(*p) && self.speaks(p);
        paths.iter().filter(hidden).count()
    }

    // The languages of the files, the one with the most files first.
    fn langs(&self, paths: &[String], act: &Sifting) -> Vec<Entry> {
        let mut langs: Vec<(&'static str, usize)> = vec![];
        for lang in paths.iter().map(|p| lang_name(p)) {
            match langs.iter_mut().find(|(l, _)| *l == lang) {
                Some((_, n)) => *n += 1,
                None => langs.push((lang, 1)),
            }
        }
        langs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let entry = |(lang, n): (&'static str, usize)| {
            let (act, on) = (act.clone(), self.lang == Some(lang));
            // A press on the one that is on shows all again.
            let to = (!on).then_some(lang);
            Entry::new(lang, "", move |_, cx| act(Sifts::Lang(to), cx))
                .note(n.to_string())
                .on(on)
        };
        langs.into_iter().map(entry).collect()
    }

    // The button that picks a language, where there is more than one.
    pub fn button(&self, id: &'static str, paths: &[String], act: &Sifting) -> Option<AnyElement> {
        let langs = self.langs(paths, act);
        if langs.len() < 2 && self.lang.is_none() {
            return None;
        }
        let button = IconButton::new(id, "Filter by language", "funnel-lines").on(self.lang.is_some());
        let menu = SearchMenu::new(SharedString::from(format!("{id}-menu")), button, langs);
        Some(menu.placeholder("Find a language").into_any_element())
    }

    // The language that is on and the files you hid, each with its way back. Nothing while all files show.
    pub fn line(&self, id: &'static str, paths: &[String], act: &Sifting) -> Option<Div> {
        let hidden = self.hidden_in(paths);
        if self.lang.is_none() && hidden == 0 {
            return None;
        }
        let bar = self.lang.map(|lang| {
            let off = act.clone();
            let filter = Filter::new("language", "Language")
                .values(lang, self.langs(paths, act))
                .on_remove(move |_, _, cx| off(Sifts::Lang(None), cx));
            div().child(FilterBar::new(id, "Filters").filter(filter))
        });
        let show = act.clone();
        let hidden = (hidden > 0).then(|| {
            let text = if hidden == 1 {
                "1 hidden file".to_owned()
            } else {
                format!("{hidden} hidden files")
            };
            Button::new(SharedString::from(format!("{id}-hidden")), text)
                .quiet()
                .tip("Show again")
                .on_click(move |_, _, cx| show(Sifts::ShowHidden, cx))
        });
        let line = div().flex().flex_none().flex_wrap().items_center().gap(tokens::SPACE_4);
        Some(line.children(bar).children(hidden))
    }

    // The same, and at its end how many of the files show, for a page that says it nowhere else.
    pub fn line_counted(&self, id: &'static str, paths: &[String], act: &Sifting, c: &Colors) -> Option<Div> {
        let count = self.picks().then(|| {
            div()
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(self.count_text(paths))
        });
        Some(self.line(id, paths, act)?.children(count))
    }

    // What the menu of a file has for it.
    pub fn entries(&self, path: &str, paths: &[String], act: &Sifting) -> Vec<Entry> {
        let (fold, all) = (act.clone(), paths.to_vec());
        let fold = if paths.iter().filter(|p| self.shows(p)).all(|p| self.folds(p)) {
            Entry::new("Unfold all files", "fold-down", move |_, cx| fold(Sifts::UnfoldAll, cx))
        } else {
            Entry::new("Fold all files", "collapse-all", move |_, cx| {
                fold(Sifts::FoldAll(all.clone()), cx);
            })
        };
        vec![hide_entry(path, act), fold]
    }

    // The arrow in the head of a file that folds it.
    pub fn arrow(&self, id: impl Into<ElementId>, path: &str, act: &Sifting) -> IconButton {
        let (label, icon) = if self.folds(path) {
            ("Unfold the file", "chevron-right")
        } else {
            ("Fold the file", "chevron-down")
        };
        let (act, path) = (act.clone(), path.to_owned());
        IconButton::new(id, label, icon).on_click(move |_, _, cx| act(Sifts::Fold(path.clone()), cx))
    }
}
