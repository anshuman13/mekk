// The page of one place: what runs there or is on its way, and the branches that can go there.
use std::time::Duration;

use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::live::{change_rows, heading, log_el, running_el};
use super::{Ask, CONTEXT, Deploy, title_el, words};
use crate::ops::data::{DeployBranch, DeployEnv, DeployStatus};
use crate::pane;
use crate::shell::wake;
use crate::theme::menu::Entry;
use crate::theme::{Colors, keys, kit, nothing, tokens};
use crate::time::now_ms;

const TYPED: Duration = Duration::from_millis(250);

// The branches that can go out, for the words in the field.
pub struct Finder {
    pub field: Entity<InputState>,
    // What they were read for. The field also tells of a change that left the words as they were.
    asked: String,
    pub found: Option<Result<Vec<DeployBranch>, String>>,
    // The row that Enter in the field opens.
    marked: usize,
    task: Option<Task<()>>,
}

impl Finder {
    pub fn new(field: Entity<InputState>) -> Self {
        Self {
            field,
            asked: String::new(),
            found: None,
            marked: 0,
            task: None,
        }
    }
}

impl Deploy {
    pub(super) fn place_env(&self) -> Option<&DeployEnv> {
        let name = self.open.as_ref()?;
        self.status.as_ref()?.envs.iter().find(|e| e.name == *name)
    }

    // What a place is called, for its tab.
    pub fn place_name(&self, name: &str) -> Option<String> {
        let env = self.status.as_ref()?.envs.iter().find(|e| e.name == name)?;
        Some(env.place.clone())
    }

    // Shows the page of a place, or the first page.
    pub(super) fn show(&mut self, name: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.press();
        self.ask = None;
        if self.open.is_none() && name.is_some() {
            keys::leave(CONTEXT, window, cx);
        }
        if name.is_some() && self.open != name {
            self.finder.field.update(cx, |f, cx| f.set_value("", window, cx));
            self.find(false, cx);
        }
        self.open = name;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(None, window, cx);
        keys::again(CONTEXT, window, cx);
    }

    pub(super) fn typed(&mut self, cx: &mut Context<Self>) {
        if self.words(cx) != self.finder.asked {
            self.find(true, cx);
        }
    }

    fn words(&self, cx: &App) -> String {
        self.finder.field.read(cx).value().trim().to_owned()
    }

    // Reads the branches for what is typed. The old ones go at once, so Enter never takes one that no longer fits.
    fn find(&mut self, typed: bool, cx: &mut Context<Self>) {
        self.finder.marked = 0;
        self.finder.found = None;
        let q = self.words(cx);
        self.finder.asked.clone_from(&q);
        let Some(chat) = self.chat.clone() else { return };
        let (api, app) = (self.api.clone(), self.app.clone());
        self.finder.task = Some(cx.spawn(async move |this, cx| {
            if typed {
                wake::tick(TYPED, cx).await;
            }
            let got = cx
                .background_spawn(async move { api.deploy_branches(&chat, &app, &q) })
                .await;
            let _ = this.update(cx, |d, cx| {
                d.finder.found = Some(got);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn rows(&self) -> &[DeployBranch] {
        match &self.finder.found {
            Some(Ok(rows)) => rows,
            _ => &[],
        }
    }

    // Whether another branch can go there now.
    fn takes_branches(&self) -> bool {
        let old = self.status.as_ref().is_none_or(DeployStatus::stuck);
        !old && self
            .place_env()
            .is_some_and(|e| e.running.is_none() && !words::takes_only_main(e))
    }

    pub(super) fn pick_marked(&mut self, cx: &mut Context<Self>) {
        self.pick(self.finder.marked, cx);
    }

    fn pick(&mut self, i: usize, cx: &mut Context<Self>) {
        let reference = self.rows().get(i).map(|b| b.reference.clone());
        let env = self.place_env().filter(|_| self.takes_branches()).cloned();
        if let (Some(reference), Some(env)) = (reference, env) {
            self.look(env, reference, cx);
        }
    }

    // The arrows go through the rows while the field keeps the focus.
    fn key(&mut self, ev: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        if !self.finder.field.focus_handle(cx).is_focused(window) {
            return;
        }
        let last = self.rows().len().saturating_sub(1);
        self.finder.marked = match ev.keystroke.key.as_str() {
            "up" => self.finder.marked.saturating_sub(1),
            "down" => (self.finder.marked + 1).min(last),
            _ => return,
        };
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn place_menu(&self, env: &DeployEnv) -> Vec<Entry> {
        let Some(s) = &self.status else { return vec![] };
        let log = env.failed.as_ref().filter(|f| !f.url.is_empty()).map(|f| {
            let url = f.url.clone();
            Entry::new("Open the log", "output", move |_, cx| cx.open_url(&url))
        });
        log.into_iter().chain([Self::service_entry(s)]).collect()
    }

    // The question about the version before. Nothing goes there without its button.
    pub(super) fn ask_back(&mut self, cx: &mut Context<Self>) {
        let env = self
            .place_env()
            .filter(|e| words::put_back(e, now_ms()).is_some())
            .cloned();
        if let Some(env) = env.filter(|_| !self.busy()) {
            self.press();
            self.ask = Some(Ask::Rollback(env));
            cx.notify();
        }
    }

    // What ran there. Only the version before can be put back.
    fn versions_el(&self, s: &DeployStatus, env: &DeployEnv, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let versions = words::versions(env, &s.head.branch, now_ms());
        if versions.is_empty() {
            return vec![];
        }
        let none = versions.len() > 1 && !versions.iter().any(|v| v.back) && words::takes_only_main(env);
        let rows = versions.into_iter().enumerate().map(|(i, v)| {
            let (icon, color) = if v.now {
                ("pass-filled", c.mark_done)
            } else {
                ("history", c.fg_muted)
            };
            let back = (v.back && !s.stuck()).then(|| {
                let back = Button::new("dp-back", "Put back").round();
                let back = back.on_click(cx.listener(|d, _, _, cx| d.ask_back(cx)));
                div().flex_none().debug_selector(|| "dp-back".into()).child(back)
            });
            pane::still(("dp-version", i))
                .mx(-tokens::SPACE_12)
                .child(kit::icon(icon, tokens::ICON, color).flex_none())
                .child(pane::name(v.when, c).flex_1())
                .child(pane::meta(v.by, c.fg_muted))
                .children(back)
        });
        let rows = div().flex().flex_col().children(rows).into_any_element();
        let none = none.then(|| kit::meta("There is no earlier version to put back.", c.fg_muted).into_any_element());
        [heading("Versions", c), rows].into_iter().chain(none).collect()
    }

    // What runs there, or why the newest deploy did not get there.
    fn head_el(s: &DeployStatus, env: &DeployEnv, c: &Colors) -> Vec<AnyElement> {
        let now = now_ms();
        if let Some(f) = &env.failed {
            let (title, under) = words::failed(env, f, &s.envs, &s.head.branch, now);
            let parts = [Some(title_el(title, under, c)), log_el(f, c), Self::log_link(f)];
            return parts.into_iter().flatten().collect();
        }
        let (title, under) = words::head(env, &s.envs, &s.head.branch, now);
        let Some(t) = &env.taken else {
            return vec![title_el(title, under, c)];
        };
        let mut parts = vec![title_el(title, words::taken(t, now), c)];
        if !t.changes.is_empty() {
            parts.push(heading("Taken back", c));
            parts.push(change_rows(&t.changes, now, c));
        }
        parts
    }

    // At the right of the head of a place.
    pub(super) fn place_buttons(&self, s: &DeployStatus, env: &DeployEnv, cx: &mut Context<Self>) -> Vec<Button> {
        if env.running.is_some() {
            return vec![];
        }
        let to = env.clone();
        let send = |id: &'static str, label: String, cx: &mut Context<Self>| {
            Button::new(id, label)
                .round()
                .loading(self.busy() && self.ask.is_none())
                .on_click(cx.listener(move |d, _, _, cx| d.look(to.clone(), String::new(), cx)))
        };
        let opens = (!env.address.is_empty() && env.deployed.is_some()).then(|| {
            let url = env.address.clone();
            Button::new("dp-open", format!("Open {}", env.words))
                .icon("link-external")
                .quiet()
                .round()
                .on_click(move |_, _, cx| cx.open_url(&url))
        });
        let mut out: Vec<Button> = opens.into_iter().collect();
        if let Some(t) = &env.taken {
            if !s.stuck() {
                out.push(send("dp-again", "Send them again".into(), cx));
            }
            out.push(Self::ask_button(
                "dp-cause",
                "Find the cause",
                words::taken_ask(env, t),
                cx,
            ));
        } else if !env.production && words::takes_only_main(env) && !s.stuck() && !words::is_out(env, &s.head.sha) {
            // Production gets it from the first page, with what goes out and how its checks went.
            out.push(send("dp-send", format!("Deploy to {}", env.words), cx).primary());
        }
        out
    }

    pub(super) fn place_el(&self, s: &DeployStatus, env: &DeployEnv, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let parts = if let Some(r) = &env.running {
            running_el(r, c)
        } else {
            let mut parts = Self::head_el(s, env, c);
            if self.takes_branches() {
                parts.push(self.branches_el(env, c, cx));
            }
            parts.extend(self.versions_el(s, env, c, cx));
            parts
        };
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(tokens::W_COLUMN + tokens::SPACE_48)
            .mx_auto()
            .gap(tokens::SPACE_16)
            .px(tokens::SPACE_24)
            .pt(tokens::SPACE_16)
            .pb(tokens::SPACE_48)
            .children(parts)
            .into_any_element()
    }

    fn branches_el(&self, env: &DeployEnv, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let label = if env.deployed.is_some() {
            "Send another branch"
        } else {
            "Send a branch"
        };
        let list = match &self.finder.found {
            None => kit::loading("dp-finding", 4).into_any_element(),
            Some(Err(e)) => {
                let retry =
                    kit::button("dp-find-retry", "Retry", c).on_click(cx.listener(|d, _, _, cx| d.find(false, cx)));
                crate::theme::failed(cx, e.clone(), Some(retry), c).into_any_element()
            }
            Some(Ok(rows)) if rows.is_empty() => {
                let text = "Only branches on GitHub can go out.";
                nothing("No branch with that name", text, None, c).into_any_element()
            }
            Some(Ok(rows)) => {
                let rows = rows.iter().enumerate().map(|(i, b)| self.branch_row(i, b, c, cx));
                div().flex().flex_col().children(rows).into_any_element()
            }
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .capture_key_down(cx.listener(|d, ev, window, cx| d.key(ev, window, cx)))
            .child(kit::search_small(&self.finder.field, c))
            .child(list);
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .child(heading(label, c))
            .child(body)
            .into_any_element()
    }

    fn branch_row(&self, i: usize, b: &DeployBranch, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let row = pane::row(SharedString::from(format!("dp-branch-{}", b.reference)), c).mx(-tokens::SPACE_12);
        let field = self.finder.field.focus_handle(cx);
        let typed = !self.finder.asked.is_empty();
        let marked = i == self.finder.marked && (typed || i > 0);
        let row = if marked { kit::at(row, Some(&field), c) } else { row };
        kit::stop(row, c, cx)
            .child(kit::icon("git-branch", tokens::ICON, c.fg_muted).flex_none())
            .child(pane::name(b.title.clone(), c).flex_1())
            .children(words::changed(&b.at, now_ms()).map(|t| pane::meta(t, c.fg_muted)))
            .on_click(cx.listener(move |d, _, _, cx| d.pick(i, cx)))
            .into_any_element()
    }
}
