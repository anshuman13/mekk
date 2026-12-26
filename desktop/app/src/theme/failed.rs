// What could not be loaded, as `kit::failed`. While a Mac does not answer the line over the page has said why and has
// Retry, and the page loads by itself when the Mac is back.
use gpui_kit::*;

use super::{Colors, kit};
use crate::net::unreached;
use crate::shell::away::{self, Away};

#[track_caller]
pub fn failed(cx: &App, text: impl Into<String>, retry: Option<Stateful<Div>>, c: &Colors) -> Div {
    let text = text.into();
    if is_said(cx, &text) {
        return kit::failed(bare(&text), None, c);
    }
    kit::failed(text, retry, c)
}

// The same for a place that shows the text alone.
pub fn reason(cx: &App, text: String) -> String {
    if is_said(cx, &text) { bare(&text) } else { text }
}

// The line over the page says why already.
fn is_said(cx: &App, text: &str) -> bool {
    away::now(cx) != Away::No && unreached(text)
}

// "Could not load trips" of "Could not load trips: <why>".
fn bare(text: &str) -> String {
    let what = text.split_once(": ").map(|(what, _)| what);
    what.unwrap_or("Could not load this").to_owned()
}

// Retry of a load, None while the Mac does not answer.
pub fn again(cx: &App, retry: Stateful<Div>) -> Option<Stateful<Div>> {
    (!away::is(cx)).then_some(retry)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_load_leaves_the_reason_to_the_line_over_the_page() {
        assert_eq!(
            super::bare("Could not load trips: The Mac does not answer"),
            "Could not load trips"
        );
        assert_eq!(super::bare("The Mac does not answer"), "Could not load this");
    }
}
