// The prompts Up and Down step through: this chat's own newest first, then the ones sent before from any chat.
use super::file_rules::{join_marks, split_marks};
use crate::protocol::ChatEvent;

pub fn prompts(events: &[ChatEvent], stored: &[String]) -> Vec<String> {
    let own = events.iter().rev().filter_map(|e| match e {
        ChatEvent::User { text, .. } => Some(text.trim()),
        _ => None,
    });
    let mut out: Vec<String> = Vec::new();
    for t in own.chain(stored.iter().rev().map(String::as_str)) {
        if !t.is_empty() && !out.iter().any(|o| o == t) {
            out.push(t.to_owned());
        }
    }
    out
}

// The prompt in the box, by its place in the list as it was when the stepping began.
pub struct Past {
    list: Vec<String>,
    at: usize,
}

impl Past {
    // The box puts the marks of a prompt's files after its words.
    pub fn shows(&self, text: &str) -> bool {
        let (words, marks) = split_marks(&self.list[self.at]);
        join_marks(&words, &marks) == text
    }

    // The text after one key, or None when the key only moves the caret: Up starts in an empty box, and a prompt of
    // several lines is left from its first or last line.
    pub fn step(
        past: &mut Option<Self>,
        up: bool,
        text: &str,
        caret: usize,
        list: impl FnOnce() -> Vec<String>,
    ) -> Option<String> {
        let on = past.as_ref().is_some_and(|p| p.shows(text));
        if up {
            if !(on || text.is_empty()) || text[..caret].contains('\n') {
                return None;
            }
            if let Some(p) = past.as_mut().filter(|_| on) {
                p.at = (p.at + 1).min(p.list.len() - 1);
            } else {
                let list = list();
                *past = (!list.is_empty()).then_some(Self { list, at: 0 });
            }
            return past.as_ref().map(|p| p.list[p.at].clone());
        }
        if !on || text[caret..].contains('\n') {
            return None;
        }
        let p = past.as_mut()?;
        if p.at == 0 {
            *past = None;
            return Some(String::new());
        }
        p.at -= 1;
        Some(p.list[p.at].clone())
    }
}
