// Go Back and Go Forward: the caret locations left by opening another file or jumping more than 10 lines.
use std::cell::Cell;

use gpui_kit::component::input::RopeExt;
use gpui_kit::*;

use super::{Editor, GoBack, GoForward};
use crate::shell::history::{Spot, Top};
use crate::workspace::files::moved_path;

const CAP: usize = 50;
const JUMP_LINES: usize = 10;

// A 1-based line and column of a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Loc {
    pub path: String,
    pub line: usize,
    pub col: usize,
}

// A file's number of lines and the time of the disk text it was read from or saved as.
type Version = (usize, Option<f64>);

#[derive(Debug, Default)]
pub struct Nav {
    pub back: Vec<Loc>,
    pub forward: Vec<Loc>,
    // Where the caret is, and in what text.
    here: Option<(Loc, Version)>,
    // The step under way, which leaves no entry of its own. Another file shown first ends it.
    going: Option<String>,
    // The line where the caret's stay in this part of the file began, which names the place in the window's trail, and
    // the one of the step under way when the trail asked for it.
    stay: usize,
    landing: Option<usize>,
    // The way Go Back or Go Forward just went, until the trail has seen it.
    walked: Cell<Option<bool>>,
}

// The caret is at another place, for the window's Back and Forward.
pub struct Placed;

impl EventEmitter<Placed> for Editor {}

fn push(list: &mut Vec<Loc>, loc: Loc) {
    if list.last().is_some_and(|l| l.path == loc.path && l.line == loc.line) {
        return;
    }
    list.push(loc);
    if list.len() > CAP {
        list.remove(0);
    }
}

impl Nav {
    // Follows the caret and keeps the place it left when that was another file or a long jump. An edit that adds or
    // removes lines and a reload from disk move the caret without a jump.
    pub fn follow(&mut self, loc: Loc, text: Version) {
        let old = self.here.replace((loc.clone(), text));
        let landing = self.landing.take();
        if self.going.take().is_some_and(|to| to == loc.path) {
            self.stay = landing.unwrap_or(loc.line);
            return;
        }
        let Some((old, had)) = old else {
            self.stay = loc.line;
            return;
        };
        if old.path != loc.path || (had == text && old.line.abs_diff(loc.line) > JUMP_LINES) {
            self.stay = loc.line;
            push(&mut self.back, old);
            self.forward.clear();
        }
    }

    pub fn step(&mut self, back: bool) -> Option<Loc> {
        let (from, to) = if back {
            (&mut self.back, &mut self.forward)
        } else {
            (&mut self.forward, &mut self.back)
        };
        let target = from.pop()?;
        if let Some((here, _)) = &self.here {
            push(to, here.clone());
        }
        self.going = Some(target.path.clone());
        self.landing = None;
        Some(target)
    }

    // The window's trail goes to a place: a step here too when it is the next one, so the two agree.
    fn arrive(&mut self, path: &str, line: usize, stay: usize) -> Loc {
        let is = |l: &Loc| l.path == path && l.line == line;
        let next = if self.back.last().is_some_and(is) {
            self.step(true)
        } else if self.forward.last().is_some_and(is) {
            self.step(false)
        } else {
            None
        };
        self.going = Some(path.to_owned());
        self.landing = Some(stay);
        next.unwrap_or(Loc {
            path: path.to_owned(),
            line,
            col: 1,
        })
    }

    pub fn moved(&mut self, from: &str, to: &str) {
        let here = self.here.iter_mut().map(|(l, _)| l);
        for loc in self.back.iter_mut().chain(&mut self.forward).chain(here) {
            if let Some(new) = moved_path(&loc.path, from, to) {
                loc.path = new;
            }
        }
    }
}

impl Editor {
    // Tells the history where the caret is, once the shown file is read and an asked line is reached.
    pub(super) fn follow_caret(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.shown() else {
            return;
        };
        let Some(doc) = self
            .docs
            .get(path)
            .filter(|d| d.loaded && (d.go_to.is_none() || d.binary || d.picture))
        else {
            return;
        };
        let (line, col, lines) = match &doc.views[self.focused] {
            Some(v) => {
                let v = v.read(cx);
                let at = v.cursor_position();
                (at.line as usize + 1, at.character as usize + 1, v.text().lines_len())
            }
            None => (1, 1, 1),
        };
        let (path, text) = (path.to_owned(), (lines, doc.mtime));
        let before = self.place();
        self.nav.follow(Loc { path, line, col }, text);
        if self.place() != before {
            cx.emit(Placed);
        }
    }

    // The shown file and the caret's stay in it, with the caret's line; none until the caret is there.
    pub fn place(&self) -> Option<Spot> {
        let Some(path) = self.shown() else {
            return Some(Spot::default());
        };
        let (here, _) = self.nav.here.as_ref()?;
        if here.path != path || self.nav.going.is_some() {
            return None;
        }
        let top = Top {
            row: here.line,
            ..Top::default()
        };
        Some(Spot::new(&["file", path, &self.nav.stay.to_string()], top))
    }

    pub fn walked(&self) -> Option<bool> {
        self.nav.walked.take()
    }

    pub fn go_to_place(&mut self, path: &str, line: usize, stay: usize, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.nav.going.as_deref() == Some(path) && self.nav.landing == Some(stay);
        let there = self.nav.going.is_none()
            && self.nav.stay == stay
            && self.shown() == Some(path)
            && self.nav.here.as_ref().is_some_and(|(l, _)| l.path == path);
        if asked || there {
            return;
        }
        let to = self.nav.arrive(path, line, stay);
        // A file that gives its place to the next one still does.
        let g = self.focused;
        let passes = self.groups[g].preview.clone().filter(|p| *p == to.path);
        self.open_at(&to.path, Some((to.line, to.col)), window, cx);
        if passes.is_some() {
            self.groups[g].preview = passes;
        }
    }

    fn go(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(to) = self.nav.step(back) {
            self.nav.walked.set(Some(back));
            self.open_at(&to.path, Some((to.line, to.col)), window, cx);
        }
    }

    pub(super) fn on_go_back(&mut self, _: &GoBack, window: &mut Window, cx: &mut Context<Self>) {
        self.go(true, window, cx);
    }

    pub(super) fn on_go_forward(&mut self, _: &GoForward, window: &mut Window, cx: &mut Context<Self>) {
        self.go(false, window, cx);
    }
}
