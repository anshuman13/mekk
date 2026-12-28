// A routine's own page: what it does, its failure with a way out, its runs, and in the side column when it runs, when it
// tells you, what it may use, its account and the tasks it added.
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};
use serde_json::Value;
use tilework_gpui::Breadcrumbs;

use super::rules::{
    account_label, can_run_now, day_word, describe, failed_run, job_account, job_name, next_text, picked_account,
    run_meta, run_opened, run_title, runs_of, tasks_of, tells, tool_ids, uses,
};
use super::view::{delete_entry, entry};
use super::{Fix, Jobs, Part, time_of};
use crate::format::capital;
use crate::hub::look;
use crate::hub::pair::{foot, opens, quiet, with_side};
use crate::hub::rows::{key, written};
use crate::hub::search::Open;
use crate::hub::search::rules::Kind;
use crate::hub::tasks::parts::task_title;
use crate::pane;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{clock, now_ms};

// The runs and tasks that show at first.
const FEW: usize = 6;

impl Jobs {
    // Under a field that was typed in while the job changed elsewhere.
    pub(super) fn line(&self, part: Part, j: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let schedule = text(j, "schedule");
        let pick = cx.listener(move |p, pick, window, cx| p.settle(part, *pick, window, cx));
        let from = |field| written(j, field, now_ms());
        match part {
            Part::Name => self
                .name
                .line("job-name-line", text(j, "name"), &from("name"), pick, &c, cx),
            Part::Prompt => self
                .prompt
                .line("job-prompt-line", text(j, "prompt"), &from("prompt"), pick, &c, cx),
            Part::Time => self
                .time
                .line("job-time-line", &time_of(schedule), &from("schedule"), pick, &c, cx),
            Part::Custom => self
                .custom
                .line("job-custom-line", schedule, &from("schedule"), pick, &c, cx),
        }
    }

    fn running<'a>(&self, j: &Row, cx: &'a App) -> Option<&'a Row> {
        let last = *runs_of(self.hub.read(cx).rows("runs"), j).first()?;
        (text(last, "status") == "running").then_some(last)
    }

    pub(super) fn page_head(&self, j: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let list = on(cx, |p: &mut Self, window, cx| p.back(window, cx));
        let path = Breadcrumbs::new("job-path").step("Routines", list).here(job_name(j));
        let mut more = vec![entry("Rename", "edit", cx, |p, window, cx| p.rename(window, cx))];
        if !runs_of(self.hub.read(cx).rows("runs"), j).is_empty() {
            let row = j.clone();
            more.push(entry("Ask about the last run", "sparkle", cx, move |p, _, cx| {
                p.ask_last(&row, cx);
            }));
        }
        more.push(delete_entry(j, cx).apart());
        let can_run = can_run_now(j, &self.prompt.text(cx), self.hub.read(cx).rows("runs"), now_ms());
        let is_on = num(j, "enabled") != 0;
        let (run, stop, flip) = (j.clone(), j.clone(), j.clone());
        // One with a folder is a session, which has a Stop of its own.
        let stops = self.running(j, cx).is_some() && text(j, "repo").is_empty();
        let first = if stops {
            press("job-stop", "Stop", pill, false, cx, move |p: &mut Self, _, cx| {
                p.stop(&stop, cx)
            })
        } else {
            press(
                "job-page-run",
                "Run now",
                pill,
                !can_run,
                cx,
                move |p: &mut Self, _, cx| {
                    p.run_now(&run, cx);
                },
            )
        };
        let label = if is_on { "Turn off" } else { "Turn on" };
        let look = if is_on { pill } else { filled };
        let turn = press("job-page-on", label, look, false, cx, move |p: &mut Self, _, cx| {
            p.flip(&flip, cx)
        });
        look::page_head(&c)
            .child(kit::icon("sync", tokens::ICON, c.fg_muted))
            .child(div().min_w_0().child(path))
            .child(menu::more("job-more", more))
            .child(div().flex_1())
            .child(first)
            .child(turn)
    }

    // Why the last run failed, with Run again and what Mordin makes of it.
    fn failed_el(&self, j: &Row, run: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let can_run = can_run_now(j, &self.prompt.text(cx), self.hub.read(cx).rows("runs"), now_ms());
        let fix = self
            .fix
            .as_ref()
            .filter(|(of, _)| *of == key(j))
            .map(|(_, f)| f.clone());
        let (again, ask) = (j.clone(), j.clone());
        let coding = !text(j, "repo").is_empty();
        let mut card = look::boxed(&c).child(
            div()
                .flex()
                .items_start()
                .gap(tokens::SPACE_8)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_strong)
                .child(kit::icon("error", tokens::ICON_ROW, c.err))
                .child(div().flex_1().min_w_0().child(run_opened(run).0)),
        );
        let row = |buttons: Vec<AnyElement>| div().flex().justify_end().gap(tokens::SPACE_8).children(buttons);
        let run_again = press(
            "job-again",
            "Run again",
            pill,
            !can_run,
            cx,
            move |p: &mut Self, _, cx| {
                p.run_now(&again, cx);
            },
        );
        let ask_fix = move |label: &'static str, cx: &Context<Self>| {
            press("job-fix", label, filled, false, cx, move |p: &mut Self, _, cx| {
                p.ask_fix(&ask, cx)
            })
        };
        card = match fix {
            _ if coding => card.child(row(vec![run_again])),
            None => card.child(row(vec![run_again, ask_fix("Ask Mordin to fix it", cx)])),
            Some(Fix::Reads) => card.child(quiet("Mordin reads the last three runs...", &c)),
            Some(Fix::Failed(why)) => card
                .child(quiet(why, &c))
                .child(row(vec![run_again, ask_fix("Try again", cx)])),
            Some(Fix::Words(words)) => {
                let (to, new) = (j.clone(), words.clone());
                card.child(look::sect("New words", "", &c).mt(px(0.)))
                    .child(look::prose(words, &c))
                    .child(row(vec![
                        press("job-fix-no", "No", pill, false, cx, |p: &mut Self, _, cx| {
                            p.fix = None;
                            cx.notify();
                        }),
                        press(
                            "job-fix-use",
                            "Use these and run",
                            filled,
                            !can_run,
                            cx,
                            move |p: &mut Self, window, cx| {
                                p.use_fix(&to, &new, window, cx);
                            },
                        ),
                    ]))
            }
        };
        card
    }

    // One run, and what it wrote while it is open.
    fn run_el(&self, r: &Row, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let id = text(r, "id").to_string();
        let open = self.runs_open.contains(&id);
        let (title, output) = run_opened(r);
        let (icon, tone) = match text(r, "status") {
            "running" => ("mark-working", c.modified),
            "ok" => ("check", c.fg_muted),
            _ => ("error", c.err),
        };
        let (took, at) = run_meta(r, now_ms());
        // A first line that is cut is whole once it is open.
        let opens = !text(r, "output").trim().is_empty();
        let row = look::tall(SharedString::from(format!("run-{id}")), &c)
            .child(kit::icon(icon, tokens::ICON_ROW, tone))
            .child(if open {
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(title)
                    .into_any_element()
            } else {
                look::name(run_title(r), &c).into_any_element()
            })
            .child(look::fact(took, c.fg_muted))
            .child(look::fact(at, c.fg_muted));
        let row = if opens {
            kit::stop(row.cursor_pointer(), &c, cx)
                .on_click(cx.listener(move |p, _, _, cx| p.toggle_run(id.clone(), cx)))
                .into_any_element()
        } else {
            row.into_any_element()
        };
        if !open || output.is_empty() {
            return row;
        }
        let lines = output
            .lines()
            .map(|l| div().min_h(tokens::LINE_READING).child(l.to_owned()));
        div()
            .child(row)
            .child(
                div()
                    .pl(tokens::SPACE_24)
                    .pt(tokens::SPACE_4)
                    .pb(tokens::SPACE_16)
                    .text_size(tokens::TEXT_READING)
                    .line_height(tokens::LINE_READING)
                    .text_color(c.fg)
                    .children(lines),
            )
            .into_any_element()
    }

    fn side_el(&self, j: &Row, narrow: bool, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let icon = |name: &str| kit::icon(name, tokens::ICON_ROW, c.fg_muted);
        let row = |id: &'static str, menu: &'static str, mark: &str, label: String, entries: Vec<Entry>| {
            let el = look::side_row(id, icon(mark), label, true, &c);
            opens(menu, el, Anchor::TopRight, entries)
        };
        let when = describe(j.get("schedule").and_then(Value::as_str));
        let mut all = vec![row(
            "job-when",
            "job-when-menu",
            "history",
            when,
            self.when_entries(j, cx),
        )];
        if text(j, "repo").is_empty() {
            let entries = self.tells_entries(j, cx);
            all.push(row(
                "job-tells",
                "job-tells-menu",
                "inbox",
                tells(j).to_owned(),
                entries,
            ));
        }
        all.push(row(
            "job-uses",
            "job-uses-menu",
            "link-external",
            uses(j),
            self.uses_entries(j, cx),
        ));
        let account = account_label(job_account(j));
        let account = if picked_account(j).is_none() {
            format!("Auto, {account}")
        } else {
            account.to_owned()
        };
        all.push(row(
            "job-account",
            "job-account-menu",
            "person",
            account,
            self.account_entries(j, cx),
        ));
        let browser = tool_ids(text(j, "tools")).iter().any(|t| t == "browser") && text(j, "repo").is_empty();
        if browser {
            all.push(quiet("Nobody watches while it uses the browser", &c).into_any_element());
        }

        let hub = self.hub.read(cx);
        let (now, at) = (now_ms(), num(j, "next_run_at"));
        let next = if num(j, "enabled") == 0 {
            "It is off".to_owned()
        } else if at > now {
            format!("{} at {}", capital(&day_word(at, now)), clock(at))
        } else {
            let text = next_text(j, hub.rows("runs"), now, &hub.paused);
            text.map_or_else(|| "Not planned yet".into(), |t| capital(&t))
        };
        let next = look::side_row("job-next", icon("calendar"), next, true, &c)
            .cursor_default()
            .into_any_element();
        let tasks: Vec<Row> = tasks_of(hub.rows("items"), j).into_iter().take(FEW).cloned().collect();
        let tasks: Vec<AnyElement> = tasks
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                let done = text(&t, "status") == "done";
                let title = task_title(&t);
                look::side_row(("job-task", i), look::ring(done, &c), title, !done, &c)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Open {
                            kind: Kind::Task,
                            profile: text(&t, "profile").to_owned(),
                            id: text(&t, "id").to_owned(),
                            said: None,
                        });
                    }))
                    .into_any_element()
            })
            .collect();
        look::side(narrow)
            .child(look::side_group("Properties", all, &c))
            .child(look::side_group("Next", [next], &c))
            .children((!tasks.is_empty()).then(|| look::side_group("Tasks it added", tasks, &c)))
    }

    fn title_el(&self, j: &Row, clash: bool, c: &Colors) -> Div {
        if !self.renaming && !clash {
            return look::title(job_name(j), c);
        }
        let field = Input::new(&self.name.input)
            .appearance(false)
            .text_size(tokens::TEXT_PAGE_TITLE);
        div()
            .mx(-tokens::SPACE_12)
            .font_weight(FontWeight::SEMIBOLD)
            .child(Styled::h(field, tokens::ROW_H))
    }

    pub(super) fn page_el(&self, j: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let clash = self.line(Part::Name, j, cx);
        let runs: Vec<Row> = runs_of(self.hub.read(cx).rows("runs"), j)
            .into_iter()
            .cloned()
            .collect();
        let failed = failed_run(j, self.hub.read(cx).rows("runs"), now_ms()).cloned();
        let when_clash = self.when_clash(j, cx);
        let when = (self.when_open || when_clash.is_some()).then(|| {
            let done = press("job-when-done", "Done", pill, false, cx, |p: &mut Self, _, cx| {
                p.toggle_when(cx)
            });
            look::boxed(&c)
                .child(self.choices(j, when_clash, cx).py(px(0.)))
                .child(foot([done]).pt(px(0.)))
        });
        let prompt = Textarea::new(&self.prompt.input)
            .appearance(false)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING);
        let mut column = div()
            .flex()
            .flex_col()
            .child(self.title_el(j, clash.is_some(), &c))
            .children(clash)
            .children(failed.map(|run| self.failed_el(j, &run, cx)))
            .children(when)
            .child(div().mx(-tokens::SPACE_12).pt(tokens::SPACE_16).child(prompt))
            .children(self.line(Part::Prompt, j, cx));
        if !runs.is_empty() {
            let shown = if self.unfolded { runs.len() } else { runs.len().min(FEW) };
            column = column
                .child(look::sect("Runs", "", &c))
                .children(runs[..shown].iter().map(|r| self.run_el(r, cx)));
            if shown < runs.len() {
                let more = pane::more("job-runs-all", runs.len() - shown, &c).mx(-tokens::SPACE_12);
                column = column.child(more.on_click(cx.listener(|p, _, _, cx| {
                    p.unfolded = true;
                    cx.notify();
                })));
            }
        }
        let narrow = self.room < look::NARROW;
        with_side(column, self.side_el(j, narrow, cx), narrow)
    }
}
