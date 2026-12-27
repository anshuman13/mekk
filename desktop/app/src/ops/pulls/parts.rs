// The pages behind the rows: Checks, Comments, Commits and What the agent found.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Button, Link};

use super::one::{Loaded, View};
use super::page::title_el;
use super::read::{around, by, name, words};
use super::{Pulls, github};
use crate::chat::findings::rules::key;
use crate::diff::Snippet;
use crate::ops::data::{CheckState, PullSide, PullThread};
use crate::protocol::{Finding, ReviewFindings};
use crate::theme::press::found;
use crate::theme::{Colors, kit, tokens};
use crate::workspace::editor::{code_lang, grammar};

fn card(el: impl IntoElement, c: &Colors) -> AnyElement {
    kit::card(c).p(tokens::SPACE_16).child(el).into_any_element()
}

fn none(text: &'static str, c: &Colors) -> AnyElement {
    div().text_color(c.fg_muted).child(text).into_any_element()
}

// "Linus asks for changes".
fn verdict(state: &str) -> &'static str {
    match state {
        "APPROVED" => " approved this",
        "CHANGES_REQUESTED" => " asks for changes",
        _ => "",
    }
}

impl Pulls {
    // The key and the button of Checks. On a page without a failed check nothing happens.
    pub(super) fn fix_failed(&mut self, cx: &mut Context<Self>) {
        let failed = |d: &Rc<Loaded>| d.checks.iter().any(|k| k.state == CheckState::Failure);
        if self.one.loaded().is_some_and(failed) {
            self.fix(cx);
        }
    }

    pub(super) fn checks_el(&self, d: &Rc<Loaded>, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let page = format!("{}/checks", d.detail.url);
        let rows = d.checks.iter().enumerate().map(|(i, k)| {
            let (icon, color) = match k.state {
                CheckState::Success => ("pass", c.ok),
                CheckState::Failure => ("error", c.err),
                CheckState::Pending => ("sync", c.fg_muted),
                CheckState::None => ("circle-outline", c.fg_muted),
            };
            let url = github::web_url(&k.url, page.clone());
            kit::stop(kit::row(("pull-check", i), c), c, cx)
                .child(kit::icon(icon, tokens::ICON, color))
                .child(kit::lines(k.name.clone(), Some(github::check_word(k.state).into()), c))
                .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted))
                .on_click(move |_, _, cx| cx.open_url(&url))
                .into_any_element()
        });
        let list = kit::list(rows.collect(), kit::LEAD_INSET, c);
        let failed = d.checks.iter().any(|k| k.state == CheckState::Failure);
        let fix = failed.then(|| {
            let fix = Button::new("pull-fix", "Fix in a chat")
                .primary()
                .tip("Fix in a chat (F)")
                .loading(self.one.fixing.is_some())
                .on_click(cx.listener(|p, _, _, cx| p.fix(cx)));
            div().flex().child(found("pull-fix", fix)).into_any_element()
        });
        let title = title_el("Checks", self.one.review.rows.checks.clone(), c);
        [title.into_any_element(), list.into_any_element()]
            .into_iter()
            .chain(fix)
            .collect()
    }

    fn to_line(&self, id: &str, path: &str, side: PullSide, line: usize, cx: &Context<Self>) -> Button {
        let path = path.to_owned();
        Button::new(SharedString::from(format!("line-of-{id}")), "Go to the line")
            .quiet()
            .on_click(cx.listener(move |p, _, window, cx| p.go_to_line(&path, side, line, window, cx)))
    }

    fn listed_thread(&self, t: &PullThread, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let place = match t.line {
            0 => name(&t.path).to_owned(),
            line => format!("{}, line {line}", name(&t.path)),
        };
        let to = (t.line > 0 && !t.solved).then(|| self.to_line(&t.id, &t.path, t.side, t.line, cx));
        card(self.thread_el(t, Some(&place), to, c, cx), c)
    }

    pub(super) fn comments_el(&self, d: &Rc<Loaded>, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let mine = &self.one.review.comments;
        let under = match mine.len() {
            0 => String::new(),
            1 => "1 is not sent yet".into(),
            n => format!("{n} are not sent yet"),
        };
        let mut parts = vec![title_el("Comments", under, c).into_any_element()];
        parts.extend(mine.iter().filter(|k| k.reply.is_none()).map(|k| {
            let to = (!k.gone).then(|| self.to_line(&k.id, &k.path, k.side, k.line, cx));
            card(self.mine_el(k, format!("You, {}. {}", k.place, k.note), to, c, cx), c)
        }));
        let (solved, open): (Vec<_>, Vec<_>) = d.detail.threads.iter().partition(|t| t.solved);
        parts.extend(open.into_iter().map(|t| self.listed_thread(t, c, cx)));
        let said = d
            .detail
            .reviews
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.body.trim().is_empty());
        parts.extend(said.map(|(i, r)| {
            let head = by(&format!("{}{}", r.author, verdict(&r.state)), &r.at);
            let el = div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_8)
                .child(div().text_color(c.fg_muted).child(head))
                .child(words(format!("pull-review-{i}"), &r.body));
            card(el, c)
        }));
        if parts.len() == 1 && solved.is_empty() {
            parts.push(none("Nobody has written anything yet.", c));
        }
        if !solved.is_empty() && !self.one.solved {
            let text = if solved.len() == 1 {
                "1 is solved".into()
            } else {
                format!("{} are solved", solved.len())
            };
            let more = kit::more_link("pull-solved", text, c).on_click(cx.listener(|p, _, _, cx| {
                p.one.solved = true;
                cx.notify();
            }));
            parts.push(div().flex().child(more).into_any_element());
        } else {
            parts.extend(solved.into_iter().map(|t| self.listed_thread(t, c, cx)));
        }
        parts
    }

    // The newest first.
    pub(super) fn commits_el(&self, d: &Rc<Loaded>, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let rows = d.detail.commits.iter().rev().map(|m| {
            let title = m.message.lines().next().unwrap_or_default().to_owned();
            let url = format!("{}/commits/{}", d.detail.url, m.oid);
            kit::stop(kit::row(SharedString::from(m.oid.clone()), c), c, cx)
                .child(kit::lines(title, Some(by(&m.author, &m.at)), c))
                .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted))
                .on_click(move |_, _, cx| cx.open_url(&url))
                .into_any_element()
        });
        let list = kit::list(rows.collect(), kit::ROW_PAD, c);
        vec![title_el("Commits", "", c).into_any_element(), list.into_any_element()]
    }

    pub(super) fn read_findings(&mut self, cx: &mut Context<Self>) {
        let Some((chat, number, era)) = self.about() else {
            return;
        };
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.pull_findings(&chat, number).map_err(|e| e.to_string()) })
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
        if self.open.is_some_and(|n| n.to_string() == new.target) {
            if self.one.view == View::Found {
                self.one.found = Some(Ok(Some(new.clone())));
            }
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
        let Some((chat, number, era)) = self.about().filter(|_| !self.one.saving) else {
            return;
        };
        self.one.saving = true;
        let (api, key) = (self.api.clone(), key(f));
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.answer_finding(&chat, action, &number.to_string(), &key) })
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
        Some(kit::card(c).py(tokens::SPACE_8).bg(c.background_quiet).child(code))
    }

    pub(super) fn found_el(&self, d: &Rc<Loaded>, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        const TITLE: &str = "What the agent found";
        let title = |text: String, under: String| title_el(text, under, c).into_any_element();
        let review = match &self.one.found {
            None => {
                return vec![
                    title(TITLE.into(), String::new()),
                    kit::loading("found-loading", 4).into_any_element(),
                ];
            }
            Some(Err(e)) => {
                let retry =
                    kit::button("found-retry", "Retry", c).on_click(cx.listener(|p, _, _, cx| p.read_findings(cx)));
                let text = format!("Could not load what the agent found: {e}");
                let failed = crate::theme::failed(cx, text, Some(retry), c);
                return vec![title(TITLE.into(), String::new()), failed.into_any_element()];
            }
            Some(Ok(review)) => review.clone().unwrap_or_default(),
        };
        let done = review.done as usize;
        let Some(f) = review.findings.first().cloned() else {
            let text = if done > 0 {
                "You have answered all of it."
            } else {
                "The agent found nothing."
            };
            let back = Link::new("found-back", "Back to the pull request")
                .on_click(cx.listener(|p, _, window, cx| p.go(View::Top, window, cx)));
            return vec![
                title(TITLE.into(), text.into()),
                div().flex().child(back).into_any_element(),
            ];
        };
        let mine = self.one.review.mine;
        let under = if mine {
            String::new()
        } else {
            format!("What you keep goes to {} with your review.", d.detail.author)
        };
        let (yes, no) = if mine {
            ("Fix it", "Leave it")
        } else {
            ("Keep", "Leave it out")
        };
        let (one, other) = (f.clone(), f.clone());
        let yes = Button::new("found-yes", yes)
            .disabled(self.one.saving)
            .on_click(cx.listener(move |p, _, _, cx| match mine {
                true => p.answer("fix", &one, cx),
                false => p.keep(&one, cx),
            }));
        let no = Button::new("found-no", no)
            .disabled(self.one.saving)
            .on_click(cx.listener(move |p, _, _, cx| p.answer("dismiss", &other, cx)));
        let failure = f.failure.clone().filter(|t| !t.trim().is_empty());
        let said = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(f.summary.clone())
            .children(failure);
        let count = format!("{TITLE}, {} of {}", done + 1, done + review.findings.len());
        let place = div().child(format!("{}, line {}", name(&f.file), f.line));
        let buttons = div().flex().gap(tokens::SPACE_8);
        [title(count, under), place.into_any_element()]
            .into_iter()
            .chain(self.finding_code(d, &f, c, cx).map(IntoElement::into_any_element))
            .chain([
                said.into_any_element(),
                buttons
                    .child(found("found-yes", yes))
                    .child(found("found-no", no))
                    .into_any_element(),
            ])
            .collect()
    }
}
