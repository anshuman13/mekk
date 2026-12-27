// The transcript of a meeting on its own page: who said what, with a search that steps from match to match.
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::Row;

use super::super::deeds::said_line;
use super::super::{Meetings, Transcript};
use super::rules::Part;
use crate::hub::long::{card_row, in_text};
use crate::hub::rows::key;
use crate::hub::tasks::search::match_hits;
use crate::theme::kit::Tip as _;
use crate::theme::{Theme, kit, tokens};

// A longer start of a line is no name.
const NAME_MAX: usize = 60;

pub struct Line {
    // The whole line, and the part of it that names who spoke. Ranges of the transcript.
    at: Range<usize>,
    who: Option<Range<usize>>,
    // The number of matches in the lines before it, and its own.
    before: usize,
    hits: Vec<Range<usize>>,
}

pub struct Said {
    lines: Vec<Line>,
    pub(super) matches: usize,
}

// The runs of characters that a search covers, as ranges of bytes. Words that touch are one match, as on the phone.
fn runs(line: &str, query: &str) -> Vec<Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    let hits = match_hits(line, query);
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut last = None;
    let ends: Vec<Range<usize>> = line.char_indices().map(|(i, c)| i..i + c.len_utf8()).collect();
    for at in hits {
        let r = ends[at].clone();
        match out.last_mut() {
            Some(run) if last == Some(at - 1) => run.end = r.end,
            _ => out.push(r),
        }
        last = Some(at);
    }
    out
}

fn who_said(line: &str) -> Option<usize> {
    line.find(": ")
        .filter(|at| *at > 0 && *at <= NAME_MAX && !line[..*at].contains(['.', '?', '!']))
}

pub fn said_of(text: &str, query: &str) -> Said {
    let mut matches = 0;
    let lines = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let from = l.as_ptr() as usize - text.as_ptr() as usize;
            let hits: Vec<Range<usize>> = runs(l, query).iter().map(|r| from + r.start..from + r.end).collect();
            let line = Line {
                at: from..from + l.len(),
                who: who_said(l).map(|n| from..from + n),
                before: matches,
                hits,
            };
            matches += line.hits.len();
            line
        })
        .collect();
    Said { lines, matches }
}

// The next match, or with `back` the one before. It goes round.
fn next(at: Option<usize>, back: bool, n: usize) -> Option<usize> {
    if n == 0 {
        return None;
    }
    Some(match (at, back) {
        (None, false) => 0,
        (None, true) => n - 1,
        (Some(i), false) => (i + 1) % n,
        (Some(i), true) => (i + n - 1) % n,
    })
}

impl Said {
    fn line_of(&self, hit: usize) -> Option<usize> {
        self.lines.iter().rposition(|l| l.before <= hit && !l.hits.is_empty())
    }
}

impl Meetings {
    pub(in crate::hub::meetings) fn transcript_field(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<InputState>, Subscription) {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Search transcript"));
        let sub = cx.subscribe(&field, |p: &mut Self, field, ev: &InputEvent, cx| match ev {
            // Enter is told as a change too, with the same words.
            InputEvent::Change => {
                let words = field.read(cx).value();
                if p.after.sought != words {
                    p.after.sought = words;
                    p.after.hit = None;
                }
                cx.notify();
            }
            InputEvent::PressEnter { shift, .. } => p.step_hit(*shift, cx),
            _ => {}
        });
        (field, sub)
    }

    fn words_said<'a>(&'a self, m: &Row, cx: &App) -> Option<(Rc<Said>, &'a str)> {
        let k = key(m);
        let (_, got) = self.transcript.as_ref().filter(|(at, _)| *at == k)?;
        let Transcript::Text(Some(t)) = got else { return None };
        let q = self.transcript_query.read(cx).value().trim().to_string();
        let said = self.said.get((k, t.len(), q.clone()), || said_of(t, &q));
        Some((said, t))
    }

    pub(super) fn step_hit(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(m) = self.open_key().and_then(|k| self.find(k, cx)) else {
            return;
        };
        let n = self.words_said(&m, cx).map_or(0, |(s, _)| s.matches);
        self.after.hit = next(self.after.hit, back, n);
        self.page.ask();
        cx.notify();
    }

    // Its title and search stay over the lines, so the steps are always in reach.
    pub(super) fn transcript_page(&mut self, m: Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        // A search hit opens at its first line with the words, once the lines are there.
        let opened = self.words_said(&m, cx).and_then(|(said, t)| {
            let i = said_line(t, self.jump.as_ref()?)?;
            let from = t.lines().nth(i)?.as_ptr() as usize - t.as_ptr() as usize;
            let line = said.lines.iter().find(|l| l.at.start == from)?;
            Some((line.before, t[line.at.clone()].trim().to_string(), line.hits.is_empty()))
        });
        if let Some((hit, line, bare)) = opened {
            self.jump = None;
            self.after.sought = self.transcript_query.read(cx).value();
            self.after.hit = (!bare).then_some(hit);
            self.page.ask();
            self.mark(line, cx);
        }
        let (n, cursor) = match self.words_said(&m, cx) {
            None => (0, None),
            Some((said, _)) => (said.lines.len(), self.after.hit.and_then(|hit| said.line_of(hit))),
        };
        self.page
            .set((0..n).map(|i| (format!("line:{i}"), None)).collect(), cursor);
        let head = self.transcript_head(&m, cx);
        let of = m.clone();
        let list = self.page.view(cx.processor(move |p: &mut Self, i: usize, _, cx| {
            p.line_row(&of, i, cx)
                .when(i + 1 == n, |d| d.pb(tokens::SPACE_48))
                .into_any_element()
        }));
        let page = self.under_fields(head, list, &c);
        self.framed(None, page, cx)
    }

    fn transcript_head(&self, m: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let k = key(m);
        let got = self.transcript.as_ref().filter(|(at, _)| *at == k).map(|t| &t.1);
        let mut end = None;
        let body = match got {
            None | Some(Transcript::Loading) => kit::loading("transcript-loading", 5),
            Some(Transcript::Failed(e)) => {
                let row = m.clone();
                let retry = kit::button("transcript-retry", "Retry", &c)
                    .on_click(cx.listener(move |p, _, _, cx| p.load_transcript(&row, cx)));
                crate::theme::failed(cx, format!("Could not load the transcript: {e}"), Some(retry), &c)
            }
            Some(Transcript::Text(None)) => kit::empty("No transcript kept for this meeting", &c),
            Some(Transcript::Text(Some(t))) => {
                let all = t.clone();
                let copy = kit::button("transcript-copy", "Copy all", &c)
                    .on_click(cx.listener(move |p, _, _, cx| p.copy(all.clone(), "Transcript", cx)));
                end = Some(copy.into_any_element());
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_8)
                    .child(kit::search(&self.transcript_query, &c))
                    .children(self.steps_el(m, cx))
            }
        };
        let head = self.part_head(m, Part::Transcript, end, cx);
        div().flex().flex_col().gap(tokens::SPACE_16).child(head).child(body)
    }

    // "3 of 10" with the way to the one before and the next.
    fn steps_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        if self.transcript_query.read(cx).value().trim().is_empty() {
            return None;
        }
        let n = self.words_said(m, cx)?.0.matches;
        let label = match (n, self.after.hit) {
            (0, _) => "No matches".into(),
            (n, Some(i)) => format!("{} of {n}", i + 1),
            (1, None) => "1 match".into(),
            (n, None) => format!("{n} matches"),
        };
        let step = |id: &'static str, tip: &'static str, icon, back: bool| {
            kit::icon_button(id, tip, icon, &c)
                .tip(tip)
                .on_click(cx.listener(move |p, _, _, cx| p.step_hit(back, cx)))
        };
        let steps = (n > 0).then(|| {
            [
                step("match-before", "Previous match", "arrow-up", true),
                step("match-next", "Next match", "arrow-down", false),
            ]
        });
        Some(
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_4)
                .min_h(tokens::H_CONTROL)
                .child(div().pr(tokens::SPACE_4).text_color(c.fg_strong).child(label))
                .children(steps.into_iter().flatten()),
        )
    }

    // Who said it over the words. The match you are at stands out from the others.
    fn line_row(&self, m: &Row, i: usize, cx: &App) -> Div {
        let c = Theme::of(cx).c;
        let Some((said, t)) = self.words_said(m, cx) else {
            return div();
        };
        let Some(line) = said.lines.get(i) else { return div() };
        let marked = self
            .marked
            .as_ref()
            .is_some_and(|(words, _)| words == t[line.at.clone()].trim());
        let part = |r: Range<usize>| {
            let marks = line.hits.iter().enumerate().filter_map(|(j, hit)| {
                let (from, to) = (hit.start.max(r.start), hit.end.min(r.end));
                let here = self.after.hit == Some(line.before + j);
                let style = if here {
                    HighlightStyle {
                        background_color: Some(c.primary),
                        color: Some(c.on_primary),
                        ..Default::default()
                    }
                } else {
                    HighlightStyle {
                        background_color: Some(c.accent_soft),
                        ..Default::default()
                    }
                };
                (from < to).then(|| (from - r.start..to - r.start, style))
            });
            StyledText::new(t[r.clone()].to_string()).with_highlights(marks)
        };
        let words = line.who.as_ref().map_or(line.at.start, |w| w.end + 2);
        let row = div()
            .px(kit::ROW_PAD)
            .py(tokens::SPACE_8)
            .when(marked, |d| d.bg(c.accent_soft))
            .children(line.who.clone().map(|who| {
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(part(who))
            }))
            .child(div().text_color(c.fg).child(part(words..line.at.end)));
        let (top, last) = (i == 0, i + 1 == said.lines.len());
        let above = if top { tokens::SPACE_8 } else { px(0.) };
        in_text(
            card_row(row.into_any_element(), top, last, Some(kit::ROW_PAD), &c),
            above,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Line, next, said_of};

    #[test]
    fn matches_are_counted_and_not_lines() {
        let t = "Ada: Vans, vans and vans\n\nAlan: no\nGrace: the V\u{e6}rnes vans";
        let said = said_of(t, "vans");
        assert_eq!((said.lines.len(), said.matches), (3, 4));
        let cut = |l: &Line| l.hits.iter().map(|r| &t[r.clone()]).collect::<Vec<_>>();
        assert_eq!(cut(&said.lines[2]), ["vans"]);
        assert_eq!([0, 2, 3].map(|hit| said.line_of(hit)), [Some(0), Some(0), Some(2)]);
        assert_eq!(said.lines[0].who.clone().map(|w| &t[w]), Some("Ada"));
        assert_eq!(said_of("We go. Now: yes", "").lines[0].who, None);
    }

    #[test]
    fn steps_go_round() {
        assert_eq!(next(None, false, 3), Some(0));
        assert_eq!(next(Some(2), false, 3), Some(0));
        assert_eq!(next(Some(0), true, 3), Some(2));
        assert_eq!(next(None, false, 0), None);
    }
}
