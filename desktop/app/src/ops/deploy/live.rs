// The first page of Going live: what customers do not have yet or what is on its way to them, and the places.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Banner, Button, Tone};

use super::{Deploy, title_el, words};
use crate::ops::data::{ChecksState, DeployEnv, DeployFailed, DeployLive, DeployRunning, DeployStatus, StepState};
use crate::theme::menu::Entry;
use crate::theme::{Colors, kit, tokens};
use crate::time::now_ms;

// The changes that show before "Show all".
const SHOWN: usize = 5;

// The checks of main go on, so the page changes by itself.
pub fn checks_run(s: &DeployStatus) -> bool {
    s.live.as_ref().is_some_and(|l| l.checks.state == ChecksState::Running)
}

// Where a deploy stopped, with its log.
pub fn failed_el(s: &DeployStatus, env: &DeployEnv, f: &DeployFailed) -> AnyElement {
    let text = words::failed(env, f, &s.envs, &s.head.branch, now_ms());
    let banner = Banner::new("dp-failed", Tone::Err, text);
    if f.url.is_empty() {
        return banner.into_any_element();
    }
    let url = f.url.clone();
    let log = Button::new("dp-log", "Open the log").on_click(move |_, _, cx| cx.open_url(&url));
    banner.button(log).into_any_element()
}

// What is on its way to a place, with its steps.
pub fn running_el(r: &DeployRunning, c: &Colors) -> Vec<AnyElement> {
    let steps = r.steps.iter().enumerate().map(|(i, step)| {
        let (icon, said) = match step.state {
            StepState::Done => ("pass-filled", "done"),
            StepState::Running => ("loading", "running"),
            StepState::Todo => ("circle-large", "to come"),
        };
        kit::still_row(("dp-step", i))
            .aria_label(format!("{}, {said}", step.name))
            .child(kit::icon(icon, tokens::ICON, c.fg_muted))
            .child(kit::lines(step.name.clone(), None, c))
            .into_any_element()
    });
    let steps: Vec<_> = steps.collect();
    let list = (!steps.is_empty()).then(|| kit::list(steps, kit::ROW_PAD, c).into_any_element());
    let title = title_el(r.title.clone(), words::started(r, now_ms()), c);
    [title].into_iter().chain(list).collect()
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

    pub(super) fn live_el(&self, s: &DeployStatus, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![];
        if let Some((live, env)) = words::live_env(s) {
            if let Some(r) = &env.running {
                parts.extend(running_el(r, c));
            } else {
                parts.extend(env.failed.as_ref().map(|f| failed_el(s, env, f)));
                parts.extend(self.waiting_el(s, live, env, c, cx));
            }
        }
        parts.push(self.places_el(s, c, cx));
        parts
    }

    // What customers do not have yet, how its checks went, and the one thing to do.
    fn waiting_el(
        &self,
        s: &DeployStatus,
        live: &DeployLive,
        env: &DeployEnv,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let out = words::is_out(env, &s.head.sha);
        let bad = !out && live.checks.state == ChecksState::Failed;
        let under = match &env.deployed {
            Some(d) if out => words::out_since(&d.changed, now_ms()).unwrap_or_default(),
            _ if bad => String::new(),
            _ => live.checks.text.clone(),
        };
        let mut parts = vec![title_el(live.title.clone(), under, c)];
        if bad {
            let banner = Banner::new("dp-checks", Tone::Err, live.checks.text.clone());
            parts.push(banner.into_any_element());
        }
        if let Some(act) = live.act {
            let button = Button::new("dp-act", live.button.clone())
                .primary()
                .loading(self.busy() && self.ask.is_none())
                .on_click(cx.listener(move |d, _, _, cx| d.act(act, cx)));
            parts.push(div().flex().child(button).into_any_element());
        }
        if !out && !env.changes.is_empty() {
            parts.push(self.changes_el(env, c, cx));
        }
        parts
    }

    fn changes_el(&self, env: &DeployEnv, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let (now, n) = (now_ms(), env.changes.len());
        let shown = if self.all { n } else { n.min(SHOWN) };
        let row = |(i, k): (usize, &crate::ops::data::DeployChange)| {
            kit::still_row(("dp-change", i))
                .child(kit::lines(k.title.clone(), Some(words::change(k, now)), c))
                .into_any_element()
        };
        let mut rows: Vec<_> = env.changes.iter().take(shown).enumerate().map(row).collect();
        let behind = env.behind.unwrap_or(n);
        if shown < n {
            let more = kit::show_all("dp-all", n, c).pl(kit::ROW_PAD);
            rows.push(
                more.on_click(cx.listener(|d, _, _, cx| {
                    d.all = true;
                    cx.notify();
                }))
                .into_any_element(),
            );
        } else if behind > n {
            // The server sends the newest ones.
            let rest = kit::meta(format!("And {} older ones", behind - n), c.fg_muted);
            rows.push(kit::still_row("dp-older").child(rest).into_any_element());
        }
        kit::list(rows, kit::ROW_PAD, c).into_any_element()
    }

    fn places_el(&self, s: &DeployStatus, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let now = now_ms();
        let rows = s.envs.iter().map(|e| {
            let name = e.name.clone();
            let runs = words::runs(e, &s.envs, &s.head.branch, now);
            kit::stop(kit::row(SharedString::from(format!("dp-place-{name}")), c), c, cx)
                .child(kit::lines(e.place.clone(), Some(runs), c))
                .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted))
                .on_click(cx.listener(move |d, _, window, cx| d.show(Some(name.clone()), window, cx)))
                .into_any_element()
        });
        let list = kit::list(rows.collect(), kit::ROW_PAD, c);
        kit::group(kit::section("Places", c), list).into_any_element()
    }
}
