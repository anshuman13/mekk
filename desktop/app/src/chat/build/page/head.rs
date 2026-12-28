// The head over the page and the conversation: where you are, the `...` menu and what can be done with what is on show.
// It is a view of its own, because it is as wide as both.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::IconButton;

use super::rules;
use super::{BuildPage, Shown, Side, feature};
use crate::chat::build::helpers::most;
use crate::chat::start;
use crate::design::pins::Turned;
use crate::hub::look;
use crate::protocol::{BuildAct, BuildPlan, BuildState, BuildView, PlanAct};
use crate::theme::kit::Tip;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::now_ms;

pub struct BuildHead {
    page: Entity<BuildPage>,
    _sub: Subscription,
}

impl BuildHead {
    pub fn new(page: Entity<BuildPage>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&page, |_, _, cx| cx.notify());
        Self { page, _sub: sub }
    }
}

impl Render for BuildHead {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        self.page.update(cx, |p, cx| p.head(&c, cx))
    }
}

// Over what stands at the right: what it is.
pub(super) fn side_head(title: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_4)
        .h(tokens::ROW_H)
        .pl(tokens::SPACE_16)
        .pr(tokens::SPACE_8)
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_muted)
        .child(kit::cut(title.into()).flex_1().min_w_0())
}

pub(super) fn hide_button(page: Entity<BuildPage>, c: &Colors) -> Stateful<Div> {
    kit::icon_button("build-side-hide", "Hide the conversation", "close", c)
        .debug_selector(|| "build-side-hide".into())
        .tip("Hide the conversation")
        .on_click(move |_, _, cx| page.update(cx, |p, cx| p.hide_side(cx)))
}

// The same over the conversation itself.
pub fn talk_head(page: Entity<BuildPage>, c: &Colors) -> Div {
    side_head("Session", c).child(hide_button(page, c))
}

impl BuildPage {
    fn head(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let shown = self.shown();
        let path = match &shown {
            Some(Shown::Plan(plan)) => self.plan_crumbs(plan, c, cx),
            Some(Shown::Build(view)) => self.build_crumbs(view, c, cx),
            None => Vec::new(),
        };
        let act = match &shown {
            _ if self.enlarged() => Vec::new(),
            Some(Shown::Plan(plan)) => self.plan_buttons(plan, cx),
            Some(Shown::Build(view)) => self.build_buttons(view, cx),
            None => Vec::new(),
        };
        let narrow = rules::talk_width(f32::from(self.room)).is_none();
        let side = if narrow {
            Some(Self::button("build-page-chat", "Session", false, cx, |p, _, cx| {
                p.back_to_chat(cx)
            }))
        } else if self.hidden && !self.enlarged() {
            let me = cx.entity();
            let show = IconButton::new("build-side-show", "Show the conversation", "layout-sidebar-right")
                .round()
                .tip("Show the conversation")
                .on_click(move |_, _, cx| me.update(cx, |p, cx| p.show_side(cx)));
            Some(show.into_any_element())
        } else {
            None
        };
        let turn = |id: &'static str, label: &'static str, icon: &'static str, to: Turned| {
            kit::icon_button(id, label, icon, c)
                .debug_selector(move || id.into())
                .tip(label)
                .on_click(cx.listener(move |p, _, _, cx| p.turn_large(to, cx)))
        };
        let turns = self.enlarged().then(|| {
            [
                turn("build-large-back", "Previous", "chevron-left", Turned::Back),
                turn("build-large-next", "Next", "chevron-right", Turned::Next),
            ]
        });
        let close = self.enlarged().then(|| {
            kit::icon_button("build-large-close", "Close", "close", c)
                .debug_selector(|| "build-large-close".into())
                .tip("Close")
                .on_click(cx.listener(|p, _, _, cx| p.close_large(cx)))
        });
        let cwd = self.store.read(cx).chats.session.cwd.clone().unwrap_or_default();
        let folder = start::rules::name(&cwd).to_owned();
        let menu = shown
            .as_ref()
            .map(|s| menu::more("build-page-more", self.entries_of(s, cx)));
        // A narrow window has only room for the page's own name.
        let folder = (!narrow).then(|| {
            [
                kit::icon("folder", tokens::ICON, c.fg_muted)
                    .flex_none()
                    .into_any_element(),
                div().flex_none().child(folder).into_any_element(),
                div()
                    .flex_none()
                    .text_color(c.fg_muted)
                    .child("\u{203a}")
                    .into_any_element(),
            ]
        });
        look::page_head(c)
            .children(folder.into_iter().flatten())
            .child(kit::icon("pass", tokens::ICON, c.fg_muted).flex_none())
            .children(path)
            .children(menu)
            .child(div().flex_1())
            .children(act)
            .children(side)
            .children(turns.into_iter().flatten())
            .children(close)
    }

    // None while Build overnight asks, which has its own.
    fn plan_buttons(&self, plan: &BuildPlan, cx: &Context<Self>) -> Vec<AnyElement> {
        if self.evening_on(plan) {
            return Vec::new();
        }
        let open = !plan.approved && !plan.started;
        let overnight = open.then(|| Self::overnight_button(plan, cx));
        overnight.into_iter().chain([self.build_all(plan, cx)]).collect()
    }

    // Approves the plan on show, with its drawings, and starts the build.
    fn build_all(&self, plan: &BuildPlan, cx: &Context<Self>) -> AnyElement {
        let gone = plan.approved || plan.started;
        let label = if gone { "Approved" } else { "Build all" };
        let off = gone || plan.waits.is_some() || self.busy;
        let rev = plan.rev.clone();
        let button = Self::main_button("build-page-build-all", label, off, cx, move |p, _, cx| {
            let (rev, night) = (rev.clone(), None);
            p.plan_act(PlanAct::Approve { rev, night }, cx, |_, _, _| {});
        });
        match plan.waits.clone().filter(|_| !gone) {
            Some(why) => div().id("build-all-waits").child(button).tip(why).into_any_element(),
            None => button,
        }
    }

    // Send back and Open it on finished work, and until then Pause or Resume of the feature. A build that runs by itself
    // through the night has Stop, and what it found has its own.
    fn build_buttons(&self, view: &BuildView, cx: &Context<Self>) -> Vec<AnyElement> {
        let part = self.feature_on(view);
        let task = self.task_on();
        if let Some(part) = part.filter(|p| p.found.is_some() && task.is_none()) {
            return self.found_buttons(view, part, cx);
        }
        let back = self.back_button(view, cx);
        if self.side_on() == Some(Side::Tried) {
            let main = Self::button("build-page-main", "Main session", false, cx, |p, _, cx| {
                p.close_side(cx)
            });
            return back.into_iter().chain([main]).collect();
        }
        let open = self.open_button(view, cx).filter(|_| task.is_none());
        if back.is_some() || open.is_some() {
            return back.into_iter().chain(open).collect();
        }
        if task.is_none() && view.parts.len() > 1 && part.is_none() && feature::is_night(view, now_ms()) {
            let stop = Self::button("build-page-stop-now", "Stop", false, cx, |p, _, cx| {
                p.stops = true;
                cx.notify();
            });
            return vec![stop];
        }
        let over = task.is_some_and(|n| self.agent_of(n).is_some_and(|at| !self.task_acts(at).0));
        let hold = part.filter(|_| !over).and_then(|part| self.hold_button(view, part, cx));
        hold.into_iter().collect()
    }

    // The commit before the first task, once the build on show has ended with changes.
    fn changed_from(&self) -> Option<String> {
        let view = self.view.as_ref().filter(|v| rules::over(v.sum.state))?;
        let changed = view.tasks.iter().any(|t| !t.commits.is_empty());
        view.base.clone().filter(|_| changed)
    }

    fn show_changes(&self, cx: &mut Context<Self>) {
        if let Some(base) = self.changed_from() {
            self.store.update(cx, |s, cx| s.show_range(base, "HEAD".into(), cx));
        }
    }

    // In a narrow window: the chat of the open task's agent, else the conversation.
    fn back_to_chat(&mut self, cx: &mut Context<Self>) {
        match self.task_on().and_then(|n| self.agent_of(n)) {
            Some(agent) => self.open_chat(agent, cx),
            None => self.uncover(cx),
        }
    }

    // Sends it and keeps nothing: the build is read again after it.
    pub(super) fn tell(&mut self, act: BuildAct, cx: &mut Context<Self>) {
        self.act(act, cx, |_, _, _| {});
    }

    // What you can do with what is on show, over the other builds of the chat and a plan that has not started.
    fn entries_of(&self, shown: &Shown<'_>, cx: &Context<Self>) -> Vec<Entry> {
        let mut all = self.acts_of(shown, cx);
        let others = self.entries().into_iter().filter(|e| !e.on).enumerate();
        all.extend(others.map(|(i, e)| {
            let me = cx.weak_entity();
            let entry = Entry::new(e.title, "history", move |_: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |p, cx| p.choose(e.pick.clone(), cx));
            });
            let entry = entry.note(e.word).group("Other builds");
            if i == 0 { entry.apart() } else { entry }
        }));
        all
    }

    fn acts_of(&self, shown: &Shown<'_>, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.weak_entity();
        let on = |f: fn(&mut Self, u32, &mut Context<Self>), n: u32| {
            let me = me.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |p, cx| f(p, n, cx));
            }
        };
        let spec = Entry::new("Open the text of the plan", "file", on(|p, _, cx| p.open_spec(cx), 0));
        let Shown::Build(view) = shown else { return vec![spec] };
        let state = view.sum.state;
        let history = Entry::new("History", "history", on(|p, _, cx| p.open_history(cx), 0));
        let mut all = vec![spec, history];
        if self.changed_from().is_some() {
            let show = on(|p, _, cx| p.show_changes(cx), 0);
            all.insert(0, Entry::new("Review changes", "source-control", show));
        }
        if self.tried_on().is_some() {
            let copy = on(
                |p, _, cx| {
                    if let Some(text) = p.tried_text() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                },
                0,
            );
            all.push(Entry::new("Copy the summary", "copy", copy));
        }
        if let Some(n) = self.task_on() {
            // That of its fix, while there is one.
            let at = self.agent_of(n).unwrap_or(n);
            let chat = self.agent_of(n).filter(|_| self.side != Some(Side::Task(at)));
            let (over, aside) = self.task_acts(at);
            let chat = chat.map(|at| {
                Entry::new(
                    "Session of this task",
                    "comment-discussion",
                    on(|p, n, cx| p.open_chat(n, cx), at),
                )
            });
            let over = over.then(|| {
                let ask = on(
                    |p, n, cx| {
                        p.agent_state.over = Some(n);
                        cx.notify();
                    },
                    at,
                );
                Entry::new("Start this task over", "refresh", ask)
            });
            let aside = aside.then(|| {
                let set = on(
                    |p, n, cx| {
                        p.agent_state.aside = Some(n);
                        cx.notify();
                    },
                    at,
                );
                Entry::new("Set this task aside", "circle-slash", set)
            });
            let own = chat.into_iter().chain(over).chain(aside).enumerate();
            all.extend(own.map(|(i, e)| if i == 0 { e.apart() } else { e }));
        }
        if rules::over(state) {
            return all;
        }
        all.extend((1..=most(view.helpers)).map(|n| {
            let label = if n == 1 {
                "One task at once".into()
            } else {
                format!("{n} tasks at once")
            };
            let set = on(|p, helpers, cx| p.tell(BuildAct::Set { helpers }, cx), n);
            let entry = Entry::toggle(label, n == view.helpers, set);
            if n == 1 { entry.apart() } else { entry }
        }));
        if state == BuildState::Running {
            let pause = on(
                |p, _, cx| {
                    let feature = None;
                    p.tell(BuildAct::Pause { now: false, feature }, cx);
                },
                0,
            );
            all.push(Entry::new("Pause after this task", "debug-pause", pause).apart());
        }
        if matches!(state, BuildState::Pausing | BuildState::Paused) {
            let resume = on(|p, _, cx| p.tell(BuildAct::Resume { feature: None }, cx), 0);
            all.push(Entry::new("Resume", "play", resume).apart());
        }
        let stop = on(
            |p, _, cx| {
                p.stops = true;
                cx.notify();
            },
            0,
        );
        all.push(Entry::new("Stop", "debug-stop", stop).danger());
        all
    }

    fn open_spec(&self, cx: &mut Context<Self>) {
        let (spec, cwd) = match self.shown() {
            Some(Shown::Plan(plan)) => {
                let cwd = self.store.read(cx).chats.session.cwd.clone();
                (plan.spec.clone(), cwd.unwrap_or_default())
            }
            Some(Shown::Build(view)) => (view.spec.clone(), self.cwd(cx)),
            None => return,
        };
        // An absolute path stays as it is.
        let path = std::path::Path::new(&cwd).join(spec);
        let path = path.to_string_lossy().into_owned();
        self.store.update(cx, |s, cx| s.show_file(path, cx));
    }
}
