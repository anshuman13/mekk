// The plan of a build: each feature with how it looks, how it behaves and its tasks. rules.rs says what stands where,
// figure.rs draws the small pictures, task.rs a task and picture.rs one picture, large. evening.rs starts it for the
// night.
mod evening;
mod figure;
mod picture;
mod rules;
mod task;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Breadcrumbs;

use super::feature::Mark;
use super::parts::{boxed, counted, open_row, page_top, rows, section, small, state_row, still_row, words};
use super::pictures::Shot;
use super::{BuildPage, Shown};
use crate::chat::markdown;
use crate::hub::pair::opens;
use crate::protocol::{BuildPlan, PlanPart, PlanTask};
use crate::theme::menu::Entry;
use crate::theme::press::on;
use crate::theme::{Colors, kit, tokens};
pub(super) use evening::settle;
pub(super) use figure::{DESKTOP_SHAPE, PHONE_SHAPE};
use figure::{Drawn, Fit, drawn};
pub(super) use rules::sentence;
use rules::{At, Behaviour, Opened};

// How wide a page of the plan gets, and one picture of it.
pub(super) const COLUMN: Pixels = px(828.);
const LARGE: Pixels = px(1100.);
// The pictures under How it looks.
const LOOK_MIN: f32 = 180.;
const LOOK_GAP: f32 = 12.;
// How much of a phone's screen shows, for its width.
const PHONE_TALL: f32 = 1.3;

pub(super) struct State {
    opened: Vec<Opened>,
    // Whose screens show where there are some of both apps.
    phone: bool,
    // The state on show in the large picture.
    state: Option<String>,
    // What should change on the drawing.
    field: Entity<InputState>,
    // The field empties with the next draw, which has the window for it.
    wipe: bool,
    evening: evening::State,
    _sub: Subscription,
}

impl State {
    pub fn new(window: &mut Window, cx: &mut Context<BuildPage>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Say what to change here"));
        let sub = cx.subscribe(&field, |p: &mut BuildPage, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                p.send_change(cx);
            }
        });
        Self {
            opened: Vec::new(),
            phone: false,
            state: None,
            field,
            wipe: false,
            evening: evening::State::new(window, cx),
            _sub: sub,
        }
    }

    // Back to its first page.
    pub fn leave(&mut self) {
        self.opened.clear();
        self.state = None;
    }

    // For another chat.
    pub fn clear(&mut self) {
        self.leave();
        self.phone = false;
        self.wipe = true;
        self.evening.clear();
    }

    pub fn wipes(&self) -> bool {
        self.wipe
    }
}

// The pictures under How it looks, beside each other.
pub(super) fn looks(pictures: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div().flex().flex_wrap().gap(px(LOOK_GAP)).children(pictures)
}

impl BuildPage {
    fn at_in<'a>(&self, plan: &'a BuildPlan) -> At<'a> {
        rules::at(plan, &self.plan_state.opened)
    }

    // One picture is on show, over the whole room of the chat.
    pub(super) fn enlarged(&self) -> bool {
        match self.shown() {
            Some(Shown::Plan(plan)) => matches!(self.at_in(plan), At::Picture(..)),
            Some(Shown::Build(view)) => self.large_in(view).is_some(),
            None => false,
        }
    }

    // How wide the middle gets.
    pub(super) fn column(&self) -> Pixels {
        if self.enlarged() { LARGE } else { COLUMN }
    }

    // Leaves out what the plan has no more.
    fn trim_opened(&mut self) {
        let n = self
            .plan_on()
            .map_or(0, |plan| rules::there(plan, &self.plan_state.opened).len());
        self.plan_state.opened.truncate(n);
    }

    fn open_in_plan(&mut self, to: Opened, cx: &mut Context<Self>) {
        self.trim_opened();
        self.plan_state.opened.push(to);
        self.moved_in_plan(cx);
    }

    pub(super) fn back_in_plan(&mut self, cx: &mut Context<Self>) {
        self.trim_opened();
        self.plan_state.opened.pop();
        self.moved_in_plan(cx);
    }

    fn moved_in_plan(&mut self, cx: &mut Context<Self>) {
        self.plan_state.state = None;
        self.scroll = ScrollHandle::new();
        cx.notify();
    }

    // The field was sent, or it is another chat's.
    pub(super) fn wipe_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.plan_state.wipe) {
            self.plan_state.field.update(cx, |f, cx| f.set_value("", window, cx));
        }
    }

    // What the test bridge says is open: "feature", "task" or "picture" with its name.
    pub(super) fn opened_in_plan(&self) -> Option<(&'static str, String)> {
        let Some(Shown::Plan(plan)) = self.shown() else {
            return None;
        };
        Some(match self.at_in(plan) {
            At::Features => ("features", plan.title.clone()),
            At::Feature(part) => ("feature", rules::feature_name(plan, part).to_owned()),
            At::Task(_, task) => ("task", task.name.clone()),
            At::Picture(_, screen) => ("picture", screen.name.clone()),
        })
    }

    // The way to the page, after its folder.
    pub(super) fn plan_crumbs(&self, plan: &BuildPlan, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut way = rules::way_to(plan, &self.plan_state.opened);
        let here = way.pop().map(|(name, _)| name.to_owned()).unwrap_or_default();
        let start = Breadcrumbs::new("plan-path");
        let steps = way.into_iter().fold(start, |path, (name, opened)| {
            let go = on(cx, move |p, _, cx| p.go_in_plan(opened.clone(), cx));
            path.step(name.to_owned(), go)
        });
        let menus = match self.at_in(plan) {
            At::Picture(_, screen) => self.picture_menus(plan, screen, c, cx),
            _ => Vec::new(),
        };
        std::iter::once(div().min_w_0().child(steps.here(here)).into_any_element())
            .chain(menus)
            .collect()
    }

    fn go_in_plan(&mut self, opened: Vec<Opened>, cx: &mut Context<Self>) {
        self.plan_state.opened = opened;
        self.moved_in_plan(cx);
    }

    // The page over the open one.
    fn over_plan(&self, plan: &BuildPlan, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let mut way = rules::way_to(plan, &self.plan_state.opened);
        way.pop();
        let (name, opened) = way.pop()?;
        let name = if way.is_empty() { "All of the plan" } else { name };
        Some(Self::back_line(name.to_owned(), c, cx, move |p, cx| {
            p.go_in_plan(opened.clone(), cx)
        }))
    }

    // What you have to know before you press Build all.
    fn above_build(&self, plan: &BuildPlan, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        if plan.started || plan.approved || self.evening_on(plan) {
            return None;
        }
        let check = plan.check.clone().filter(|_| plan.new_check).map(|command| {
            let change = Self::plain_button("build-check-change", "Change", cx, |p, window, cx| {
                p.talk_about("Change the check command: ".into(), window, cx)
            });
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_8)
                .child(kit::icon("check", tokens::ICON, c.fg_muted).flex_none())
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_wrap()
                        .min_w_0()
                        .items_center()
                        .gap_x(tokens::SPACE_4)
                        .child(small("New check after each task:", c.fg_muted))
                        .child(small(command, c.fg_strong).font_family(tokens::FONT_CODE)),
                )
                .child(change)
        });
        let account = plan.account.as_ref().map(|name| format!("Runs on {name}"));
        let lines = [account, plan.waits.clone()].into_iter().flatten();
        let lines: Vec<Div> = lines.map(|line| small(line, c.fg_muted)).collect();
        if check.is_none() && lines.is_empty() {
            return None;
        }
        let strip = boxed(c)
            .debug_selector(|| "build-page-above".into())
            .bg(c.surf_bg)
            .py(tokens::SPACE_8)
            .mb(tokens::SPACE_24)
            .children(check)
            .children(lines);
        Some(strip)
    }

    pub(super) fn plan_body(&self, plan: &BuildPlan, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let body = match self.at_in(plan) {
            At::Features => self.features(plan, c, cx),
            At::Feature(part) => self.feature(plan, part, c, cx),
            At::Task(_, task) => self.plan_task(plan, task, c, cx),
            At::Picture(_, screen) => return self.plan_picture(plan, screen, c, cx).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .children(self.above_build(plan, c, cx))
            .children(self.over_plan(plan, c, cx))
            .child(body)
            .into_any_element()
    }

    // The width the parts have.
    pub(super) fn body_width(&self) -> f32 {
        let room = f32::from(self.room);
        let beside = match self.layout() {
            super::Layout::Beside(w) => w,
            _ if self.side_on().is_some() && !self.enlarged() => super::rules::talk_width(room).unwrap_or_default(),
            _ => 0.,
        };
        let page = (room - beside).min(f32::from(self.column()));
        (page - 2. * f32::from(tokens::SPACE_40)).max(200.)
    }

    // Several features, each with its own page. What was decided stands under them.
    fn features(&self, plan: &BuildPlan, c: &Colors, cx: &Context<Self>) -> Div {
        let features = plan.parts.iter().map(|part| {
            let id = part.id.clone();
            let el = open_row(format!("build-part-{id}"), c).debug_selector(|| format!("build-part-{id}"));
            state_row(el, Mark::Waiting, &part.name, rules::sentence(&part.notice), None, c)
                .on_click(cx.listener(move |p, _, _, cx| p.open_in_plan(Opened::Feature(id.clone()), cx)))
        });
        div()
            .flex()
            .flex_col()
            .children(self.evening_panel(plan, c, cx))
            .child(page_top(&plan.title, plan.goal.clone(), c))
            .child(counted("Features", plan.parts.len().to_string(), c).child(rows(features)))
            .children(self.behaviour(plan, c, cx))
    }

    fn feature(&self, plan: &BuildPlan, part: &PlanPart, c: &Colors, cx: &Context<Self>) -> Div {
        let alone = plan.parts.len() == 1;
        let text = if part.spec.is_some() {
            String::new()
        } else if alone {
            plan.goal.clone()
        } else {
            rules::sentence(&part.notice)
        };
        let agreed = part.spec.as_deref();
        let agreed = agreed.map(|text| markdown(&format!("plan-feature-{}", part.id), text));
        let all = drawn(plan, std::slice::from_ref(part));
        let tasks = rules::tasks_of(std::slice::from_ref(part));
        // With screens of both apps you pick whose are shown.
        let phones = all.iter().filter(|d| d.shot.phone).count();
        let app = self.look_app(all.len(), phones);
        let looks = (!all.is_empty()).then(|| {
            let shown: Vec<_> = all
                .iter()
                .filter(|d| app.is_none_or(|phone| d.shot.phone == phone))
                .collect();
            let tabs = app.map(|phone| Self::app_tabs(phone, c, cx));
            section("How it looks", tabs, c).child(self.looks_of(&shown, c, cx))
        });
        // Those of a feature that one agent builds are written when it starts.
        let own = part.spec.is_none();
        let own = own.then(|| counted("Tasks", tasks.len().to_string(), c).child(Self::task_rows(&tasks, c, cx)));
        div()
            .flex()
            .flex_col()
            .children(if alone { self.evening_panel(plan, c, cx) } else { None })
            .child(page_top(rules::feature_name(plan, part), text, c).children(agreed))
            .children(looks)
            .children(if alone { self.behaviour(plan, c, cx) } else { None })
            .children(own)
    }

    // Those of the Mac or of the phone, where there are some of both.
    pub(super) fn app_tabs(phone: bool, c: &Colors, cx: &Context<Self>) -> Div {
        let tab = |id: &'static str, label: &'static str, to: bool| {
            kit::seg_item(id, label, phone == to, c)
                .debug_selector(move || id.into())
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.plan_state.phone = to;
                    cx.notify();
                }))
        };
        kit::segmented(
            [
                tab("build-look-mac", "Mac", false),
                tab("build-look-phone", "Phone", true),
            ],
            c,
        )
    }

    // A picture opens large.
    fn looks_of(&self, shown: &[&Drawn<'_>], c: &Colors, cx: &Context<Self>) -> Div {
        let pictures = shown.iter().map(|d| {
            let to = Opened::Picture(d.screen.id.clone());
            self.figure(d, d.name(), self.look_fit(&d.shot), to, c, cx)
        });
        looks(pictures)
    }

    // Three in a line where they fit.
    pub(super) fn look_fit(&self, shot: &Shot) -> Fit {
        let width = self.body_width();
        let fits = ((width + LOOK_GAP) / (LOOK_MIN + LOOK_GAP)).floor().clamp(1., 3.);
        let wide = ((width - LOOK_GAP * (fits - 1.)) / fits).floor();
        let tall = if shot.phone {
            wide * PHONE_TALL
        } else {
            wide / DESKTOP_SHAPE
        };
        Fit::tall(shot, wide, tall.floor())
    }

    // Whose screens show where there are some of both apps, None where all are of one.
    pub(super) fn look_app(&self, all: usize, phones: usize) -> Option<bool> {
        (phones > 0 && phones < all).then_some(self.plan_state.phone)
    }

    pub(super) fn behaviour(&self, plan: &BuildPlan, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let lines = rules::behaviours(plan);
        let open = !plan.started;
        let lines = lines
            .iter()
            .enumerate()
            .map(|(i, line)| Self::behaves(i, line, open, c, cx));
        let lines: Vec<AnyElement> = lines.collect();
        (!lines.is_empty()).then(|| section("How it behaves", None, c).child(rows(lines)))
    }

    // A decision can be changed in the chat until the build starts.
    fn behaves(i: usize, line: &Behaviour, open: bool, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let said = words(line.text.clone(), line.why.clone(), c);
        let Some(what) = line.decision.clone().filter(|_| open) else {
            return still_row(("build-behaves", i)).child(said).into_any_element();
        };
        let me = cx.weak_entity();
        let change = Entry::new("Change this", "edit", {
            let what = what.clone();
            move |window, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.talk_about(format!("Change \u{201c}{what}\u{201d}: "), window, cx);
                });
            }
        });
        let copy = Entry::new("Copy", "copy", move |_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(what.clone()));
        });
        let row = open_row(("build-decision", i), c).child(said);
        let row = opens(("build-decision-menu", i), row, Anchor::TopLeft, vec![change, copy]);
        div()
            .debug_selector(move || format!("build-decision-{i}"))
            .child(row)
            .into_any_element()
    }

    // Starts a message in the box of the conversation.
    pub(super) fn talk_about(&mut self, start: String, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(cx);
        let _ = self.host.update(cx, |t, cx| {
            t.composer.update(cx, |b, cx| b.type_in(start, window, cx));
        });
    }

    // Each opens its own page.
    fn task_rows(tasks: &[&PlanTask], c: &Colors, cx: &Context<Self>) -> Div {
        rows(tasks.iter().map(|t| {
            let n = t.n;
            let el =
                open_row(("build-plan-task", n as usize), c).debug_selector(move || format!("build-plan-task-{n}"));
            state_row(el, Mark::Waiting, &t.name, String::new(), None, c)
                .on_click(cx.listener(move |p, _, _, cx| p.open_in_plan(Opened::Task(n), cx)))
        }))
    }
}
