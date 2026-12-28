// What a step changed in files, as its lines: the counts at the end of the step, and the lines under it once it is open.
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::Value;

use crate::chat::composer::pending::changes;
use crate::diff::Snippet;
use crate::diff::cards;
use crate::theme::{Colors, tokens};
use crate::workspace::editor::{code_lang, grammar};

// Longer texts are not compared; the step then shows what it was given.
const MOST_TEXT: usize = 200_000;
const MOST_LINES: usize = 200;

pub struct Edits {
    pub add: usize,
    pub del: usize,
    files: Vec<(String, Snippet)>,
}

impl Edits {
    pub fn of(tool: &str, input: &Value) -> Option<Self> {
        let made = changes(tool, input);
        let size = made
            .iter()
            .map(|m| m.new.len() + m.old.map_or(0, str::len))
            .sum::<usize>();
        if made.is_empty() || size > MOST_TEXT {
            return None;
        }
        let files: Vec<(String, Snippet)> = made
            .iter()
            .map(|m| {
                let lines = Snippet::new(m.old.unwrap_or_default(), m.new, grammar(code_lang(m.path)));
                (m.path.to_owned(), lines)
            })
            .collect();
        let counts = files.iter().map(|(_, lines)| lines.counts());
        let (add, del) = counts.fold((0, 0), |(a, d), (add, del)| (a + add, d + del));
        Some(Self { add, del, files })
    }

    pub fn draw(&self, cwd: &str, c: &Colors, cx: &App) -> Div {
        let card = |(path, lines): &(String, Snippet)| {
            let (add, del) = lines.counts();
            let path = path
                .strip_prefix(cwd)
                .map_or(path.as_str(), |p| p.trim_start_matches('/'));
            let shown = lines.rows().min(MOST_LINES);
            let more = lines.rows() - shown;
            div()
                .mt(tokens::SPACE_4)
                .rounded(tokens::R_CONTROL)
                .border_1()
                .border_color(c.border_card)
                .overflow_hidden()
                .child(cards::card_head(path, add, del, c))
                .children((0..shown).map(|ix| lines.row(ix, cx)))
                .when(more > 0, |d| {
                    d.child(
                        div()
                            .px(tokens::SPACE_16)
                            .py(tokens::SPACE_4)
                            .text_color(c.fg_muted)
                            .child(format!("{more} more lines")),
                    )
                })
        };
        div().flex().flex_col().children(self.files.iter().map(card))
    }
}
