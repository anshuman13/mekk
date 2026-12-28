// The page of the search for more work: its prompt, where it looks and what came of it. A search says only at its end
// what it found, so while one runs it looks at all of its places.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::super::BuildPage;
use super::super::super::parts::{boxed, open_row, page_top, rows, section, state_row, still_row, words};
use super::super::rules::{LOOKING, Mark, look_row};
use super::rules::did_with;
use crate::protocol::{BuildPart, BuildView};
use crate::theme::Colors;

const PLACES: [&str; 3] = ["The built app", "What the reviews found", "Open tasks on the Board"];

impl BuildPage {
    pub(in super::super) fn look_body(&self, view: &BuildView, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let text = "When your own features are built or wait for you, an agent looks for more with this prompt.";
        let prompt = view.more.clone().map(|prompt| {
            div()
                .debug_selector(|| "build-look-prompt".into())
                .child(boxed(c).child(prompt))
        });
        let (at, word) = match look_row(view, &[]) {
            Some(_) => (Mark::Working, Some("Looking")),
            None => (Mark::Done, None),
        };
        let places = PLACES
            .into_iter()
            .enumerate()
            .map(|(i, name)| state_row(still_row(("build-look-place", i)), at, name, String::new(), word, c));
        let found: Vec<_> = view.parts.iter().filter(|p| p.found.is_some()).collect();
        let did = (!found.is_empty()).then(|| {
            let all = found.into_iter().map(|part| Self::did_row(part, c, cx));
            section("What it did with it", None, c).child(rows(all))
        });
        div()
            .flex()
            .flex_col()
            .children(self.question_panel(view, c, cx))
            .child(page_top(LOOKING, text.into(), c).children(prompt))
            .child(section("What it looked at", None, c).child(rows(places)))
            .children(did)
            .into_any_element()
    }

    fn did_row(part: &BuildPart, c: &Colors, cx: &Context<Self>) -> Stateful<Div> {
        let id = part.id.clone();
        let name = SharedString::from(format!("build-look-{id}"));
        open_row(name, c)
            .child(words(part.name.clone(), did_with(part), c))
            .on_click(cx.listener(move |p, _, _, cx| p.open_part(Some(id.clone()), cx)))
    }
}
