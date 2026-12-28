// The first page of Going live: what customers do not have yet or what is on its way to them, and at the side the places and
// how the checks went.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::{AskAgent, Deploy, title_el, words};
use crate::chat::transcript::timeline::code_block;
use crate::ops::data::{
    CheckState, ChecksState, DeployBroken, DeployChange, DeployEnv, DeployFailed, DeployRunning, DeployStatus,
    StepState,
};
use crate::ops::pulls::side::{SIDE_W, check_mark, group, row, value};
use crate::pane;
use crate::theme::kit::Tip as _;
use crate::theme::menu::Entry;
use crate::theme::{Colors, kit, tokens};
use crate::time::now_ms;

// The changes that show before "Show more".
const SHOWN: usize = 12;

// The checks of main go on, so the page changes by itself.
pub fn checks_run(s: &DeployStatus) -> bool {
    s.live.as_ref().is_some_and(|l| l.checks.state == ChecksState::Running)
}

// What is on its way to a place, with its steps.
pub fn running_el(r: &DeployRunning, c: &Colors) -> Vec<AnyElement> {
    let steps = r.steps.iter().enumerate().map(|(i, step)| {
        let (icon, color, said) = match step.state {
            StepState::Done => ("pass-filled", c.mark_done, "done"),
            StepState::Running => ("mark-half", c.mark_going, "running"),
            StepState::Todo => ("mark-empty", c.fg_muted, "to come"),
        };
        pane::still(("dp-step", i))
            .mx(-tokens::SPACE_12)
            .aria_label(format!("{}, {said}", step.name))
            .child(kit::icon(icon, tokens::ICON_ROW, color).flex_none())
            .child(pane::name(step.name.clone(), c))
            .into_any_element()
    });
    let title = title_el(r.title.clone(), words::started(r, now_ms()), c);
    let steps = div().flex().flex_col().children(steps).into_any_element();
    vec![title, steps]
}

pub fn change_rows(changes: &[DeployChange], now: i64, c: &Colors) -> AnyElement {
    let row = |(i, k): (usize, &DeployChange)| {
        pane::still(("dp-change", i))
            .mx(-tokens::SPACE_12)
            .child(kit::icon("git-commit", tokens::ICON, c.fg_muted).flex_none())
            .child(pane::name(k.title.clone(), c).flex_1())
            .child(pane::meta(words::change(k, now), c.fg_muted))
    };
    let rows = changes.iter().enumerate().map(row);
    div().flex().flex_col().children(rows).into_any_element()
}

// The last lines of a deploy that failed.
pub fn log_el(f: &DeployFailed, c: &Colors) -> Option<AnyElement> {
    (!f.lines.is_empty()).then(|| code_block(&words::log(f), c.fg, c))
}

impl Deploy {
    pub(super) fn live_menu(&self, cx: &mut Context<Self>) -> Vec<Entry> {
        let me = cx.entity().downgrade();
        let refresh = Entry::new("Refresh", "refresh", move |_, cx| {
            let _ = me.update(cx, |d, cx| d.refresh(cx));
        });
        let Some(s) = &self.status else { return vec![refresh] };
        let me = cx.entity().downgrade();
        let env = words::live_env(s).map(|(_, e)| e.clone());
        let anyway = env.filter(|_| words::can_go_anyway(s)).map(|env| {
            Entry::new("Deploy anyway", "rocket", move |_, cx| {
                let _ = me.update(cx, |d, cx| d.look(env.clone(), String::new(), cx));
            })
        });
        anyway.into_iter().chain([refresh, Self::service_entry(s)]).collect()
    }

    // What the head of the page can do: send, or get what is wrong repaired.
    pub(super) fn live_buttons(&self, s: &DeployStatus, cx: &mut Context<Self>) -> Vec<Button> {
        if let Some(b) = &s.broken {
            return vec![Self::ask_button("dp-mend", "Fix with the agent", b.ask.clone(), cx)];
        }
        let Some((live, env)) = words::live_env(s).filter(|(_, e)| e.running.is_none()) else {
            return vec![];
        };
        let failed = env.failed.as_ref();
        let act = live.act.map(|act| {
            let label = if failed.is_some() && act == crate::ops::data::LiveAct::Deploy {
                "Deploy again".to_owned()
            } else {
                live.button.clone()
            };
            let button = Button::new("dp-act", label)
                .round()
                .loading(self.busy() && self.ask.is_none())
                .on_click(cx.listener(move |d, _, _, cx| d.act(act, cx)));
            if failed.is_some() { button } else { button.primary() }
        });
        let fix = failed.map(|f| Self::ask_button("dp-fix", "Fix with the agent", words::failed_ask(env, f), cx));
        act.into_iter().chain(fix).collect()
    }

    pub(super) fn ask_button(id: &'static str, label: &'static str, ask: String, cx: &Context<Self>) -> Button {
        Button::new(id, label)
            .primary()
            .round()
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(AskAgent(ask.clone()))))
    }

    pub(super) fn live_el(&self, s: &DeployStatus, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut parts = vec![];
        if let Some(b) = &s.broken {
            parts.extend(Self::broken_el(b, c));
        }
        if let Some((_, env)) = words::live_env(s) {
            if let Some(r) = &env.running {
                parts.extend(running_el(r, c));
            } else {
                parts.extend(self.waiting_el(s, env, c, cx));
            }
        }
        let main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .max_w(tokens::W_COLUMN)
            .gap(tokens::SPACE_16)
            .children(parts);
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap(tokens::SPACE_48)
            .pt(tokens::SPACE_16)
            .pb(tokens::SPACE_48)
            .pl(px(56.))
            .pr(tokens::SPACE_48)
            .child(main)
            .child(self.side_el(s, c, cx))
            .into_any_element()
    }

    // What customers do not have yet, or why the newest deploy did not reach them and then what waits.
    fn waiting_el(&self, s: &DeployStatus, env: &DeployEnv, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(live) = &s.live else { return vec![] };
        let now = now_ms();
        let out = words::is_out(env, &s.head.sha);
        let under = match &env.deployed {
            Some(d) if out => words::out_since(&d.changed, now).unwrap_or_default(),
            _ if live.checks.state == ChecksState::Failed => format!("{}.", live.checks.text.trim_end_matches('.')),
            _ => words::customers_have(env, &s.envs, &s.head.branch, now),
        };
        let mut parts = vec![];
        if let Some(f) = &env.failed {
            let (title, why) = words::failed(env, f, &s.envs, &s.head.branch, now);
            parts.push(title_el(title, why, c));
            parts.extend(log_el(f, c));
            parts.extend(Self::log_link(f));
            parts.push(heading(live.title.clone(), c));
        } else {
            parts.push(title_el(live.title.clone(), under, c));
        }
        if !out && !env.changes.is_empty() {
            parts.push(self.changes_el(env, c, cx));
        }
        parts
    }

    pub(super) fn log_link(f: &DeployFailed) -> Option<AnyElement> {
        let url = Some(f.url.clone()).filter(|u| !u.is_empty())?;
        let open = Button::new("dp-log", "Open the whole log")
            .quiet()
            .icon("link-external");
        let open = open.on_click(move |_, _, cx| cx.open_url(&url));
        Some(div().flex().ml(-tokens::SPACE_8).child(open).into_any_element())
    }

    // The mistake in the deploy file, over what runs as it was before it.
    fn broken_el(b: &DeployBroken, c: &Colors) -> Vec<AnyElement> {
        vec![
            title_el("Nothing can go out", b.says.clone(), c),
            code_block(&b.near, c.fg, c),
        ]
    }

    fn changes_el(&self, env: &DeployEnv, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let (now, n) = (now_ms(), env.changes.len());
        let shown = if self.all { n } else { n.min(SHOWN) };
        let behind = env.behind.unwrap_or(n);
        let end = if shown < n {
            let more = pane::more("dp-all", n - shown, c).mx(-tokens::SPACE_12);
            let more = more.on_click(cx.listener(|d, _, _, cx| {
                d.all = true;
                cx.notify();
            }));
            Some(more.into_any_element())
        } else {
            // The server sends the newest ones.
            (behind > n).then(|| {
                let rest = pane::meta(format!("And {} older ones", behind - n), c.fg_muted);
                pane::still("dp-older")
                    .mx(-tokens::SPACE_12)
                    .child(rest)
                    .into_any_element()
            })
        };
        div()
            .flex()
            .flex_col()
            .child(change_rows(&env.changes[..shown], now, c))
            .children(end)
            .into_any_element()
    }

    fn side_el(&self, s: &DeployStatus, c: &Colors, cx: &mut Context<Self>) -> Div {
        let now = now_ms();
        let hover = c.background_row_hover;
        let places = s.envs.iter().map(|e| {
            let name = e.name.clone();
            let (mark, text) = if e.running.is_some() {
                (("mark-half", c.mark_going), "On its way".to_owned())
            } else {
                let mark = match (&e.failed, &e.deployed) {
                    (Some(_), _) => ("mark-failed", c.err),
                    (None, Some(_)) => ("pass-filled", c.mark_done),
                    (None, None) => ("mark-empty", c.fg_muted),
                };
                (mark, words::runs_short(e, &s.head.branch, now))
            };
            let el = row(SharedString::from(format!("dp-place-{name}")), mark, e.place.clone(), c)
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .child(value(text, c.fg_muted).max_w(px(150.)).truncate())
                .tip(words::runs(e, &s.envs, &s.head.branch, now))
                .on_click(cx.listener(move |d, _, window, cx| d.show(Some(name.clone()), window, cx)));
            kit::stop(el, c, cx).into_any_element()
        });
        let places: Vec<AnyElement> = places.collect();
        let checks = s.live.as_ref().map(|l| &l.checks).filter(|k| !k.text.is_empty());
        let checks = checks.map(|k| {
            let state = match k.state {
                ChecksState::Passed => CheckState::Success,
                ChecksState::Failed => CheckState::Failure,
                ChecksState::Running => CheckState::Pending,
                ChecksState::None => CheckState::None,
            };
            let line = row("dp-checks", check_mark(state, c), k.text.clone(), c).tip(k.text.clone());
            group("Checks", vec![line.into_any_element()], c)
        });
        div()
            .flex_none()
            .w(SIDE_W)
            .text_size(tokens::TEXT_SMALL)
            .when(!places.is_empty(), |d| d.child(group("Places", places, c)))
            .children(checks)
    }
}

// A smaller title inside the page.
pub fn heading(text: impl Into<SharedString>, c: &Colors) -> AnyElement {
    div()
        .pt(tokens::SPACE_12)
        .text_size(tokens::TEXT_BODY)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_strong)
        .child(text.into())
        .into_any_element()
}
