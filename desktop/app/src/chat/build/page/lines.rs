// What a build says in the conversation, such as "Refund list for staff is done": a small card that opens what it is
// about on the page.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::BuildPage;
use super::parts::words;
use super::rules::Pick;
use crate::format::capital;
use crate::protocol::BuildRun;
use crate::theme::{Colors, kit, tokens};
use crate::time::{now_ms, stamp};

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub struct Said {
    // The id of the build, or the slug of a plan that is ready.
    run: String,
    // "part-list", "task-9", "check", "end" or "plan".
    about: String,
    title: String,
    detail: String,
}

impl Said {
    pub fn is_plan(&self) -> bool {
        self.about == PLAN
    }
}

const PLAN: &str = "plan";

// "<slug>:plan:<when>", at the end of the turn that wrote it.
fn plan_ready(id: &str, text: &str) -> Option<Said> {
    let (rest, at) = id.rsplit_once(':')?;
    let (slug, about) = rest.rsplit_once(':')?;
    let known = about == PLAN && !slug.is_empty() && !slug.contains(':') && at.parse::<u64>().is_ok();
    known.then(|| Said {
        run: slug.to_owned(),
        about: PLAN.to_owned(),
        title: text.to_owned(),
        detail: String::new(),
    })
}

// The server names such a line "<build>:<what it is about>:<when>", and starts its text with the build's title.
pub fn said(id: &str, text: &str, builds: &[BuildRun]) -> Option<Said> {
    if let Some(plan) = plan_ready(id, text) {
        return Some(plan);
    }
    let of = |r: &BuildRun| id.strip_prefix(r.id.as_str())?.strip_prefix(':')?.rsplit_once(':');
    let run = builds.iter().filter(|r| r.engine).find(|r| of(r).is_some())?;
    let (about, _) = of(run)?;
    let title = run.title.strip_prefix("Build: ").unwrap_or(&run.title);
    // With several builds in the chat it says which one.
    let own = |r: &&BuildRun| r.engine && r.chat_id == run.chat_id;
    let words = if builds.iter().filter(own).count() > 1 {
        text.to_owned()
    } else {
        let rest = text.strip_prefix(title).and_then(|t| t.strip_prefix(": "));
        rest.map_or_else(|| text.to_owned(), capital)
    };
    let (title, detail) = words.split_once(". ").unwrap_or((&words, ""));
    Some(Said {
        run: run.id.clone(),
        about: about.to_owned(),
        title: title.trim_end_matches('.').to_owned(),
        detail: detail.to_owned(),
    })
}

// Its mark, what happened and in quieter words when or to what.
fn line(id: String, icon: (&'static str, Hsla), title: String, under: String, c: &Colors) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .flex()
        .items_start()
        .gap(tokens::SPACE_8)
        .py(tokens::SPACE_8)
        .text_size(tokens::TEXT_SMALL)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(tokens::LINE_SMALL)
                .child(kit::icon(icon.0, tokens::ICON_ROW, icon.1)),
        )
        .child(words(title, under, c))
}

pub fn card(said: Said, at: i64, page: Entity<BuildPage>, c: &Colors) -> AnyElement {
    let over = c.background_row_hover;
    let when = stamp(at, now_ms());
    let detail = if said.detail.is_empty() {
        when
    } else {
        format!("{when} · {}", said.detail)
    };
    let icon = if said.title.ends_with(" is done") {
        ("pass-filled", c.primary)
    } else if said.title.ends_with(" needs you") {
        ("mark-question", c.fg_strong)
    } else {
        ("pass", c.fg_muted)
    };
    let id = format!("build-said-{}-{}", said.run, said.about);
    line(id, icon, said.title.clone(), detail, c)
        .rounded(tokens::R_CONTROL)
        .cursor_pointer()
        .hover(move |d| d.bg(over))
        .on_click(move |_, _, cx| page.update(cx, |p, cx| p.show_said(&said, cx)))
        .into_any_element()
}

// The plan waits for you. An older plan of the chat is only named, because the page has the newest.
pub fn plan_card(said: &Said, page: Entity<BuildPage>, c: &Colors, cx: &App) -> AnyElement {
    let over = c.background_row_hover;
    let plan = page.read(cx).newest_plan().filter(|p| p.slug == said.run);
    let title = plan.map(|p| p.title.clone()).unwrap_or_default();
    let newest = page.read(cx).has_newest(&said.run);
    line(
        "build-plan-read".into(),
        ("pass", c.fg_strong),
        said.title.clone(),
        title,
        c,
    )
    .when(newest, |d| {
        d.debug_selector(|| "build-plan-read".into())
            .rounded(tokens::R_CONTROL)
            .cursor_pointer()
            .hover(move |d| d.bg(over))
            .on_click(move |_, _, cx| page.update(cx, |p, cx| p.read_plan(cx)))
    })
    .into_any_element()
}

impl BuildPage {
    fn has_newest(&self, slug: &str) -> bool {
        self.key.plan.as_ref().is_some_and(|(s, _)| s == slug)
    }

    // A plan that is being built is on the page of its build.
    fn read_plan(&mut self, cx: &mut Context<Self>) {
        self.leave_talk(cx);
        if self.newest_plan().is_some_and(|p| !p.started) {
            self.choose(Pick::Plan, cx);
        }
    }

    fn show_said(&mut self, said: &Said, cx: &mut Context<Self>) {
        self.leave_talk(cx);
        if !matches!(self.shown(), Some(super::Shown::Build(v)) if v.sum.id == said.run) {
            self.choose(Pick::Build(said.run.clone()), cx);
        }
        if let Some(part) = said.about.strip_prefix("part-") {
            return self.open_part(Some(part.to_owned()), cx);
        }
        self.open_part(None, cx);
        if let Some(n) = said.about.strip_prefix("task-").and_then(|n| n.parse().ok()) {
            self.open_task(n, cx);
        }
    }
}
