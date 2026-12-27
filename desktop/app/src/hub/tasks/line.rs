// The end of a task's row on Home and Tasks: how far its steps are, that it repeats, and who asked or does it.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::repeat::is_repeat;
use super::rules::check_items;
use crate::hub::look::{face, fact};
use crate::hub::rows::{asked, person};
use crate::theme::{Colors, kit, tokens};

// What of it shows, from Display options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub steps: bool,
    pub who: bool,
}

impl Default for Facts {
    fn default() -> Self {
        Self { steps: true, who: true }
    }
}

// "1/3".
pub fn steps_of(r: &Row) -> Option<String> {
    let steps = check_items(text(r, "text"));
    let done = steps.iter().filter(|s| s.done).count();
    (!steps.is_empty()).then(|| format!("{done}/{}", steps.len()))
}

pub fn facts(r: &Row, show: Facts, c: &Colors) -> Vec<AnyElement> {
    let steps = steps_of(r).filter(|_| show.steps);
    let repeats = is_repeat(text(r, "text"));
    let who = match text(r, "assignee").trim() {
        "" if asked(r) => person(r),
        who => who,
    };
    let steps = steps.map(|n| fact(n, c.fg_muted).into_any_element());
    let repeats = repeats.then(|| kit::icon("sync", tokens::ICON, c.fg_muted).into_any_element());
    let who = (show.who && !who.is_empty()).then(|| face(who).into_any_element());
    [steps, repeats, who].into_iter().flatten().collect()
}
