// What the agent found in it, which stands with the comments: you keep it as your own or leave it out.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::Button;

use super::Pulls;
use super::diff::{around, head_el, name};
use super::one::{Asks, Loaded, READING};
use crate::chat::findings::rules::key;
use crate::diff::Snippet;
use crate::ops::data::{CheckState, PullAt, PullSide};
use crate::protocol::{Finding, ReviewFindings};
use crate::theme::press::found;
use crate::theme::{Colors, kit, tokens};
use crate::workspace::editor::{code_lang, grammar};

impl Pulls {
    // The key of the box about failed checks. Without a failed check nothing happens.
    pub(super) fn fix_failed(&mut self, cx: &mut Context<Self>) {
        let failed = |d: &Rc<Loaded>| d.checks.iter().any(|k| k.state == CheckState::Failure);
        if self.one.loaded().is_some_and(failed) {
            self.start(Asks::Fix, cx);
        }
    }

    pub(super) fn read_findings(&mut self, cx: &mut Context<Self>) {
        let Some((at, era)) = self.about().filter(|(at, _)| !at.chat.is_empty()) else {
            return;
        };
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.pull_findings(&at.chat, at.number).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |p, cx| {
                if p.one.era == era {
                    p.one.found = Some(got);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // The chat has answered, or one was answered in another app.
    pub(super) fn took_findings(&mut self, new: &ReviewFindings, cx: &mut Context<Self>) {
        let here = |at: &PullAt| at.number.to_string() == new.target && !at.chat.is_empty();
        if self.open.as_ref().is_some_and(here) {
            self.one.found = Some(Ok(Some(new.clone())));
            self.read_one(cx);
        }
    }

    // Its line stays with your comment when it is in the change.
    fn keep(&mut self, f: &Finding, cx: &mut Context<Self>) {
        let Some(d) = self.one.loaded().cloned().filter(|_| !self.one.saving) else {
            return;
        };
        let failure = f.failure.as_deref().filter(|t| !t.trim().is_empty());
        let text = [Some(f.summary.as_str()), failure];
        let text = text.into_iter().flatten().collect::<Vec<_>>().join("\n\n");
        let mut body = json!({
            "id": uuid::Uuid::new_v4().to_string(), "path": f.file, "line": f.line, "side": PullSide::Right, "text": text,
            "finding": key(f), "sha": self.sha(),
        });
        if let Some((_, _, quote)) = around(&d, &f.file, f.line) {
            body["quote"] = json!(quote);
        }
        self.one.saving = true;
        let f = f.clone();
        let kept = move |p: &mut Self, got: Result<(), String>, cx: &mut Context<Self>| {
            p.one.saving = false;
            match got {
                Ok(()) => p.answer("dismiss", &f, cx),
                Err(e) => p.one.refused = Some(e),
            }
        };
        self.write("comment", body, kept, cx);
        cx.notify();
    }

    fn answer(&mut self, action: &'static str, f: &Finding, cx: &mut Context<Self>) {
        let Some((at, era)) = self.about().filter(|_| !self.one.saving) else {
            return;
        };
        self.one.saving = true;
        let (api, key) = (self.api.clone(), key(f));
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.answer_finding(&at.chat, action, &at.number.to_string(), &key) })
                .await;
            let _ = this.update(cx, |p, cx| {
                if p.one.era != era {
                    return;
                }
                p.one.saving = false;
                match got {
                    Ok(left) => {
                        p.one.found = Some(Ok(left));
                        p.read_one(cx);
                    }
                    Err(e) => p.one.refused = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn finding_code(&self, d: &Rc<Loaded>, f: &Finding, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let code = match around(d, &f.file, f.line) {
            Some((patch, rows, _)) => div().children(rows.map(|i| patch.row(i, cx))),
            None => {
                let lines = f.code.as_ref()?.lines.join("\n");
                Snippet::new(&lines, &lines, grammar(code_lang(&f.file))).draw(cx)
            }
        };
        Some(
            div()
                .py(tokens::SPACE_4)
                .rounded(tokens::R_ROW)
                .bg(c.background_quiet)
                .child(code),
        )
    }

    // Each finding without an answer. On your own pull request there is nobody to tell, so it is fixed or left.
    pub(super) fn found_els(&self, d: &Rc<Loaded>, c: &Colors, cx: &Context<Self>) -> Vec<Div> {
        let review = match &self.one.found {
            Some(Ok(Some(review))) => review,
            Some(Err(e)) => {
                let retry =
                    kit::button("found-retry", "Try again", c).on_click(cx.listener(|p, _, _, cx| p.read_findings(cx)));
                let text = format!("Could not load what the agent found: {e}");
                return vec![crate::theme::failed(cx, text, Some(retry), c)];
            }
            _ => return vec![],
        };
        let mine = self.one.review.mine;
        let row = |(i, f): (usize, &Finding)| {
            let (one, other) = (f.clone(), f.clone());
            let (yes, no) = if mine {
                ("Fix it", "Leave it")
            } else {
                ("Keep as my comment", "Leave it out")
            };
            let yes = Button::new(("found-yes", i), yes)
                .round()
                .disabled(self.one.saving)
                .on_click(cx.listener(move |p, _, _, cx| match mine {
                    true => p.answer("fix", &one, cx),
                    false => p.keep(&one, cx),
                }));
            let no = Button::new(("found-no", i), no)
                .quiet()
                .disabled(self.one.saving)
                .on_click(cx.listener(move |p, _, _, cx| p.answer("dismiss", &other, cx)));
            let failure = f.failure.clone().filter(|t| !t.trim().is_empty());
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_8)
                .child(head_el(
                    "Agent",
                    String::new(),
                    Some(format!("Found in {}, line {}", name(&f.file), f.line)),
                    c,
                ))
                .child(f.summary.clone())
                .children(failure.map(|t| div().text_color(c.fg_muted).child(t)))
                .children(self.finding_code(d, f, c, cx))
                .child(
                    div()
                        .flex()
                        .gap(tokens::SPACE_4)
                        .child(found(format!("found-yes-{i}"), yes))
                        .child(found(format!("found-no-{i}"), no)),
                )
        };
        review.findings.iter().enumerate().map(row).collect()
    }

    // What the row of the agent says at the side: it reads, how much it found, or nothing.
    pub(super) fn agent_text(&self) -> Option<String> {
        let agent = self.one.review.rows.agent.as_ref()?;
        Some(match agent.text.as_str() {
            READING => READING.to_owned(),
            "1" => "1 finding".to_owned(),
            n if n.parse::<usize>().is_ok() => format!("{n} findings"),
            other => other.to_owned(),
        })
    }
}
