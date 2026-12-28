// The window for a new routine, and the menus that both it and a routine's page have: when it runs, when it tells you, what
// it may use and its account. Nothing is saved before Make routine.
use std::rc::Rc;

use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, edited, num, text};
use serde_json::{Value, json};
use tilework_gpui::{Button, Modal, Prop, SearchMenu};

use super::rules::{
    ACCOUNTS, DAY_NAMES, DAYS, KINDS, PRESETS, account_label, describe, job_account, parse_schedule, picked_account,
    schedule_of, server_tools, tells, toggle_tool, tool_ids, tool_name, uses,
};
use super::{Jobs, Part, obj, rules};
use crate::format::capital;
use crate::hub::board::rules::repo_name;
use crate::hub::pair::{WINDOW_W, name_field, quiet, words_field};
use crate::hub::rows::key;
use crate::theme::menu::Entry;
use crate::theme::{Theme, kit, tokens};
use crate::time::{clock_text, now_ms};

const NAME: &str = "jobs:new:name";
const PROMPT: &str = "jobs:new:prompt";
const BROWSER: &str = "With your pages signed in, and nobody watches";

// What a menu changes on a routine, with whether other choices of it may follow.
type Pick = Rc<dyn Fn(&mut Jobs, &Row, Value, &mut Window, &mut Context<Jobs>)>;

impl Jobs {
    pub fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start_new(None, window, cx);
    }

    // The window, with one of the three to start from.
    pub fn start_new(&mut self, preset: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let mut row = rules::new_job(uuid::Uuid::new_v4().to_string(), "work", now_ms());
        self.new_name.fill(NAME.into(), "", window, cx);
        self.new_prompt.fill(PROMPT.into(), "", window, cx);
        if let Some(p) = preset.and_then(|i| PRESETS.get(i)) {
            row.insert("schedule".into(), json!(p.schedule));
            row.insert("quiet".into(), json!(i32::from(p.quiet)));
            self.new_name.input.update(cx, |i, cx| i.set_value(p.name, window, cx));
            self.new_prompt
                .input
                .update(cx, |i, cx| i.set_value(p.prompt, window, cx));
        }
        let s = parse_schedule(row.get("schedule").and_then(Value::as_str));
        self.time.fill("jobs:new:time".into(), &s.time, window, cx);
        self.custom
            .fill("jobs:new:custom".into(), text(&row, "schedule"), window, cx);
        self.when_open = false;
        self.refused = None;
        self.menu = None;
        self.draft = Some(row);
        self.load_uses(cx);
        self.new_name.input.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    pub fn stash_new(&self, cx: &mut App) {
        if self.draft.is_some() {
            self.new_name.stash(cx);
            self.new_prompt.stash(cx);
        }
    }

    // Closes the window and keeps its words.
    fn close_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stash_new(cx);
        self.leave_new(window, cx);
    }

    // Escape gives them up.
    pub fn drop_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_name.clear(window, cx);
        self.new_prompt.clear(window, cx);
        self.leave_new(window, cx);
    }

    fn leave_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.draft, self.menu, self.when_open) = (None, None, false);
        self.focus.focus(window, cx);
        cx.notify();
    }

    // The schedule of the window with the time or line that was typed, or why it is none.
    fn new_schedule(&self, row: &Row, cx: &App) -> Result<String, &'static str> {
        let s = parse_schedule(row.get("schedule").and_then(Value::as_str));
        if !self.when_open || s.kind == "hourly" {
            return Ok(text(row, "schedule").to_owned());
        }
        if s.kind == "custom" {
            let typed = self.custom.text(cx).trim().to_owned();
            return if rules::valid_schedule(&typed) {
                Ok(typed)
            } else {
                Err("Not a schedule Mordin can run")
            };
        }
        let time = clock_text(&self.time.text(cx)).ok_or("Write the time as HH:MM")?;
        Ok(schedule_of(&s.kind, &s.day, &time))
    }

    pub fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.draft.clone() else { return };
        let (name, prompt) = (self.new_name.text(cx), self.new_prompt.text(cx));
        if name.trim().is_empty() || prompt.trim().is_empty() {
            return;
        }
        cx.notify();
        let schedule = match self.new_schedule(&row, cx) {
            Ok(s) => s,
            Err(why) => {
                self.refused = Some(why.into());
                return;
            }
        };
        let hub = self.hub.read(cx);
        if !hub.ready {
            self.refused = Some(format!("Not saved. {}", hub.message));
            return;
        }
        let made = json!({
            "name": name.trim(), "prompt": prompt, "schedule": schedule, "enabled": 1,
            "quiet": row.get("quiet"), "tools": row.get("tools"), "account": row.get("account"),
            "repo": row.get("repo"),
        });
        let row = edited(&row, &obj(made.clone()), now_ms());
        self.hub
            .update(cx, |h, cx| h.edit_row("jobs", row.clone(), obj(made), cx));
        self.drop_new(window, cx);
        self.made = Some(row.clone());
        self.open_job(&row, window, cx);
        self.say(format!("It runs: {}", describe(Some(&schedule))), None, cx);
    }

    // Writes a choice of a menu to the window or to the routine of the page.
    fn choose(&mut self, of: &Row, patch: Value, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let new = self.draft.as_ref().is_some_and(|d| key(d) == key(of));
        if new {
            if let (Some(row), Value::Object(patch)) = (self.draft.as_mut(), patch) {
                row.extend(patch);
                let schedule = text(row, "schedule").to_owned();
                self.time
                    .fill("jobs:new:time".into(), &super::time_of(&schedule), window, cx);
                self.custom.fill("jobs:new:custom".into(), &schedule, window, cx);
            }
        } else if let Some(schedule) = patch.get("schedule").and_then(Value::as_str) {
            let old = text(of, "schedule");
            self.edit(of, json!({ "schedule": schedule, "next_run_at": null }), cx);
            self.time
                .put(&super::time_of(schedule), &super::time_of(old), window, cx);
            self.custom.put(schedule, old, window, cx);
        } else {
            self.edit(of, patch, cx);
        }
        self.refused = None;
        cx.notify();
    }

    fn picks(&self, j: &Row, cx: &Context<Self>) -> impl Fn(String, bool, Value) -> Entry + use<> {
        let (me, row) = (cx.weak_entity(), j.clone());
        let pick: Pick = Rc::new(|p, row, patch, window, cx| p.choose(row, patch, window, cx));
        move |label, on, patch| {
            let (me, row, pick) = (me.clone(), row.clone(), pick.clone());
            Entry::toggle(label, on, move |window, cx| {
                let _ = me.update(cx, |p, cx| pick(p, &row, patch.clone(), window, cx));
            })
        }
    }

    pub fn when_entries(&self, j: &Row, cx: &Context<Self>) -> Vec<Entry> {
        let now = j.get("schedule").and_then(Value::as_str);
        let s = parse_schedule(now);
        let pick = self.picks(j, cx);
        let of = |kind: &str, day: &str| {
            let schedule = schedule_of(kind, day, &s.time);
            let on = s.kind == kind && (kind != "weekly" || s.day == day);
            pick(describe(Some(&schedule)), on, json!({ "schedule": schedule }))
        };
        let days = DAYS.iter().zip(DAY_NAMES).map(|(d, _)| of("weekly", d)).collect();
        let mut out = vec![of("weekdays", ""), of("daily", ""), of("hourly", "")];
        out.push(Entry::within("Once a week", days));
        if s.kind == "custom" {
            out.push(pick(describe(now), true, json!({ "schedule": now })));
        }
        let me = cx.weak_entity();
        out.push(
            Entry::new("Another day or time", "", move |_, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.menu = None;
                    p.when_open = true;
                    cx.notify();
                });
            })
            .apart(),
        );
        out
    }

    pub fn tells_entries(&self, j: &Row, cx: &Context<Self>) -> Vec<Entry> {
        let quiet = num(j, "quiet") != 0;
        let pick = self.picks(j, cx);
        vec![
            pick("When it found something".into(), quiet, json!({ "quiet": 1 })),
            pick("Every time".into(), !quiet, json!({ "quiet": 0 })),
        ]
    }

    pub fn uses_entries(&self, j: &Row, cx: &Context<Self>) -> Vec<Entry> {
        let (tools, repo) = (text(j, "tools"), text(j, "repo"));
        let picked = tool_ids(tools);
        let pick = self.picks(j, cx);
        let tool = |label: String, id: &str| {
            let to = Some(toggle_tool(tools, id)).filter(|t| !t.is_empty());
            pick(label, picked.iter().any(|t| t == id), json!({ "tools": to }))
        };
        let mut out = Vec::new();
        // One in a folder is a session of its own, which has the tools of a session.
        if repo.is_empty() {
            out.push(Entry::toggle("Tasks and meetings", true, |_, _| {}).about("Always"));
            out.push(tool("The browser".into(), "browser").about(BROWSER));
            let mut known = vec!["browser".to_owned()];
            // The browser has its own row.
            for s in self.servers.iter().filter(|s| s.name != "browser") {
                let id = server_tools(&s.name);
                if !known.contains(&id) {
                    out.push(tool(s.name.trim_start_matches("claude.ai ").to_owned(), &id));
                    known.push(id);
                }
            }
            for id in picked.iter().filter(|id| !known.contains(id)) {
                out.push(tool(capital(&tool_name(id)), id));
            }
        }
        let mut folders = vec![pick("No folder".into(), repo.is_empty(), json!({ "repo": null }))];
        folders.extend(
            self.repos
                .iter()
                .map(|r| pick(r.name.clone(), r.cwd == repo, json!({ "repo": r.cwd }))),
        );
        if !repo.is_empty() && self.repos.iter().all(|r| r.cwd != repo) {
            folders.push(pick(repo_name(repo), true, json!({ "repo": repo })));
        }
        out.push(
            Entry::within("A folder", folders)
                .about("Works in a copy, you approve the changes")
                .apart(),
        );
        out
    }

    pub fn account_entries(&self, j: &Row, cx: &Context<Self>) -> Vec<Entry> {
        let picked = picked_account(j);
        let pick = self.picks(j, cx);
        let auto = Row::from_iter([("profile".to_owned(), json!(text(j, "profile")))]);
        let mut out = vec![
            pick("Auto".into(), picked.is_none(), json!({ "account": null })).note(account_label(job_account(&auto))),
        ];
        out.extend(ACCOUNTS.map(|(id, label)| pick(label.into(), picked == Some(id), json!({ "account": id }))));
        out
    }

    fn chip(&self, id: &'static str, prop: Prop, entries: Vec<Entry>, cx: &Context<Self>) -> AnyElement {
        let me = cx.weak_entity();
        SearchMenu::new(id, prop, entries)
            .nested()
            .open(self.menu == Some(id))
            .on_open_change(move |open, _, cx| {
                let open = *open;
                let _ = me.update(cx, |p, cx| {
                    p.menu = open.then_some(id);
                    cx.notify();
                });
            })
            .into_any_element()
    }

    // The kinds, the day and the time as fields, for what the menu has no row for.
    pub fn choices(&self, j: &Row, clash: Option<Div>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let s = parse_schedule(j.get("schedule").and_then(Value::as_str));
        let (kind, day) = (s.kind.as_str(), s.day.as_str());
        let me = cx.weak_entity();
        let to = |schedule: String| {
            let (row, me) = (j.clone(), me.clone());
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |p, cx| {
                    p.choose(&row, json!({ "schedule": schedule.clone() }), window, cx);
                });
            }
        };
        let kinds: Vec<_> = KINDS
            .iter()
            .map(|(k, label)| {
                let next = if *k == "custom" {
                    rules::custom_start(now_ms())
                } else {
                    schedule_of(k, day, &s.time)
                };
                let chip = kit::chip(SharedString::from(format!("job-kind-{k}")), *label, kind == *k, &c);
                if kind == *k { chip } else { chip.on_click(to(next)) }
            })
            .collect();
        let days: Vec<_> = DAYS
            .iter()
            .map(|d| {
                kit::chip(SharedString::from(format!("job-day-{d}")), *d, day == *d, &c)
                    .on_click(to(schedule_of("weekly", d, &s.time)))
            })
            .collect();
        let chips = || div().flex().flex_wrap().gap(tokens::SPACE_6);
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .py(tokens::SPACE_12)
            .child(chips().children(kinds))
            .when(kind == "weekly", |d| d.child(chips().children(days)))
            .when(kind == "custom", |d| {
                d.child(Input::new(&self.custom.input).small())
                    .child(quiet("A day and time, or a cron line", &c))
            })
            .when(kind != "custom" && kind != "hourly", |d| {
                d.child(div().w(px(104.)).child(Input::new(&self.time.input).small()))
            })
            .children(clash)
    }

    pub fn new_el(&self, cx: &mut Context<Self>) -> Option<Modal> {
        let c = Theme::of(cx).c;
        let row = self.draft.clone()?;
        let coding = !text(&row, "repo").is_empty();
        let schedule = row.get("schedule").and_then(Value::as_str);
        let when = Prop::new("job-new-when", describe(schedule)).icon("history");
        let tell = Prop::new("job-new-tells", format!("Tells me {}", tells(&row).to_lowercase())).icon("inbox");
        let may = Prop::new("job-new-uses", uses(&row)).icon("link-external");
        let label = if picked_account(&row).is_none() {
            format!("Auto, {}", account_label(job_account(&row)))
        } else {
            account_label(job_account(&row)).to_owned()
        };
        let account = Prop::new("job-new-account", label).icon("person");
        let mut chips = vec![self.chip("job-new-when-menu", when, self.when_entries(&row, cx), cx)];
        if !coding {
            chips.push(self.chip("job-new-tells-menu", tell, self.tells_entries(&row, cx), cx));
        }
        chips.push(self.chip("job-new-uses-menu", may, self.uses_entries(&row, cx), cx));
        chips.push(self.chip("job-new-account-menu", account, self.account_entries(&row, cx), cx));
        let browser = !coding && tool_ids(text(&row, "tools")).iter().any(|t| t == "browser");
        let warns = browser.then(|| {
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_6)
                .child(kit::icon("warning", tokens::ICON, c.warn))
                .child(quiet(
                    "It uses the browser with your pages signed in, and nobody watches",
                    &c,
                ))
        });
        let refused = self.refused.clone().map(|t| kit::notice(&c).text_color(c.fg).child(t));
        let off = self.new_name.text(cx).trim().is_empty() || self.new_prompt.text(cx).trim().is_empty();
        let make = Button::new("job-make", "Make routine")
            .primary()
            .round()
            .disabled(off)
            .on_click(cx.listener(|p, _, window, cx| p.make(window, cx)));
        let close = cx.listener(|p, _: &ClickEvent, window, cx| p.close_new(window, cx));
        let more = self.when_open.then(|| self.choices(&row, None, cx));
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(name_field(&self.new_name.input))
            .child(words_field(&self.new_prompt.input))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(tokens::SPACE_4)
                    .pt(tokens::SPACE_8)
                    .children(chips),
            )
            .children(more)
            .children(warns)
            .children(refused);
        Some(
            Modal::new("job-window", "New routine", close)
                .width(WINDOW_W)
                .focus(&self.new_name.input.focus_handle(cx))
                .child(body)
                .button(make),
        )
    }

    // A field that was typed in while the routine changed elsewhere.
    pub fn when_clash(&self, j: &Row, cx: &mut Context<Self>) -> Option<Div> {
        match parse_schedule(j.get("schedule").and_then(Value::as_str)).kind.as_str() {
            "hourly" => None,
            "custom" => self.line(Part::Custom, j, cx),
            _ => self.line(Part::Time, j, cx),
        }
    }
}
