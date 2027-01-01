// The page Changes: the box that says what comes next with the commit's message, the changed files with a tick on each that
// goes in, and beside them the change of the chosen one. A stopped merge has its places there (`clash.rs`).
use std::rc::Rc;

use crate::theme::kit::Tip as _;
use gpui_kit::component::input::{Escape, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Checkbox, IconButton};

use super::rules::{self, Next, SUBJECT_MAX};
use super::step::{self, CommitBox, Shows};
use super::ticks::{self, Row, Tick};
use super::{AskRun, CONTEXT, Changes, Draft, Keys, Leads, NextChange, PreviousChange, ShowCopies, ShowHistory, frame};
use crate::diff::{counts, hide_entry};
use crate::net::ConflictSide;
use crate::theme::dialog::Dialog;
use crate::theme::in_view::rows_in_view;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, dialog, file_icon, kit, nothing, tokens};

const LIST_W: Pixels = px(368.);
const ROW_H: Pixels = tokens::H_CONTROL;

// What a checkbox shows for it.
fn mark_of(tick: Tick) -> Option<bool> {
    match tick {
        Tick::On => Some(true),
        Tick::Off => Some(false),
        Tick::Half => None,
    }
}

// The box over the files.
pub(super) fn boxed(c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_col()
        .mb(tokens::SPACE_12)
        .rounded(tokens::R_CONTROL)
        .border_1()
        .border_color(c.border_card)
        .bg(c.background_lane_card)
}

impl Changes {
    fn entry(
        &self,
        label: &'static str,
        icon: &'static str,
        on: bool,
        act: fn(&mut Changes, &mut Context<Changes>),
        cx: &Context<Self>,
    ) -> Entry {
        let me = cx.weak_entity();
        Entry::new(label, icon, move |_, cx| {
            let _ = me.update(cx, act);
        })
        .disabled(!on)
    }

    fn amend_entry(&self, cx: &Context<Self>) -> Entry {
        let amend = self.amend.is_some();
        let git = self.next.as_ref().is_some_and(|n| n.git);
        let why = self.last.blocked.filter(|_| !amend);
        let can = self.busy.is_none() && git && !self.halts() && why.is_none();
        let act = |ch: &mut Changes, cx: &mut Context<Changes>| {
            if ch.amend.is_some() {
                ch.end_amend(cx);
            } else {
                ch.start_amend(cx);
            }
        };
        self.entry("Change the last commit", "edit", can, act, cx)
            .note("A")
            .on(amend)
            .about(why.unwrap_or_default())
    }

    fn head(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let idle = self.busy.is_none();
        let git = self.next.as_ref().is_some_and(|n| n.git);
        let remote = self.next.as_ref().is_some_and(|n| n.remote);
        let pulls = idle && remote && !self.halts() && self.pushing().is_none();
        let undoes = !self.can_undo().0.is_empty();
        let menu = vec![
            self.entry("Get the newest", "repo-pull", pulls, Changes::pull, cx)
                .note("U"),
            self.entry("Kept copies", "history", true, |_, cx| cx.emit(ShowCopies(None)), cx),
            self.entry(
                "Compare two versions",
                "diff",
                git,
                |_, cx| cx.emit(ShowHistory { compare: true }),
                cx,
            ),
            self.amend_entry(cx),
            self.entry("Refresh", "refresh", true, Changes::refresh, cx),
            self.entry("Undo all changes", "trash", idle && undoes, Changes::ask_undo_all, cx)
                .apart(),
        ];
        let path = frame::path(&self.folder, cx);
        let path = if self.by_places() {
            path.step("Changes", on(cx, |_, _, cx| cx.notify())).here("Conflict")
        } else {
            path.here("Changes")
        };
        let branch = self
            .status
            .as_ref()
            .map(|s| s.branch.clone())
            .filter(|b| git && !b.is_empty());
        let branch = branch.map(|branch| {
            let (copied, fg) = (branch.clone(), c.fg);
            div()
                .id("scm-branch")
                .flex_none()
                .max_w(px(280.))
                .truncate()
                .px(tokens::SPACE_8)
                .font_family(tokens::FONT_CODE)
                .text_size(tokens::TEXT_META)
                .font_weight(FontWeight::NORMAL)
                .text_color(c.fg_muted)
                .cursor_pointer()
                .hover(move |d| d.text_color(fg))
                .child(branch)
                .tip(format!(
                    "Copy the name. {}",
                    rules::fetched_text(self.last_fetch, crate::time::now_ms() as f64)
                ))
                .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copied.clone())))
        });
        frame::head(path, c)
            .child(menu::more("scm-more", menu))
            .child(div().flex_1())
            .children(branch)
            .child(
                IconButton::new("scm-session", "Open the session", "comment")
                    .round()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Leads::Chat))),
            )
    }

    // The message and its button, which is the filled one unless another box stands over it.
    fn commit_box(&self, main: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let text = self.text(cx);
        let rows = self.list();
        let ticks = self.ticks_of(&rows);
        let can = self.can_write() && self.ask.is_none();
        let count = rules::subject_len(&text);
        let amend = self.amend.is_some();
        let writing = self.busy == Some("message");
        let outside = self.staged_outside().len();
        let remote = self.next.as_ref().is_some_and(|n| n.remote);
        let pushes = remote && !amend && can;
        let label = if amend {
            ticks::amend_label(&ticks, outside)
        } else if pushes {
            "Commit and push".to_owned()
        } else {
            ticks::commit_label(&ticks, outside)
        };
        // Any failure has the same way out, so git's or the model's own text is in the tooltip.
        let failed = self.unwritten.clone().map(|e| {
            div()
                .id("scm-unwritten")
                .text_color(c.err)
                .child("The message could not be written. Write it yourself, or try again.")
                .tip(e)
                .into_any_element()
        });
        let help = if writing {
            let line = div().text_color(c.fg_muted);
            Some(line.child("Writing it from your changes…").into_any_element())
        } else {
            failed
        };
        let mut button = Button::new("scm-commit", label)
            .round()
            .tip("Commit and push (⇧⌘Enter), commit only (⌘Enter)")
            .disabled(!can)
            .on_click(cx.listener(move |ch, _, _, cx| ch.commit_then(pushes, cx)));
        if main && !writing {
            button = button.primary();
        }
        if !amend {
            let only = self
                .entry("Commit only", "git-commit", can, Changes::commit, cx)
                .note("⌘ ↵");
            button = button.others(vec![only, self.amend_entry(cx)]);
        }
        let write = IconButton::new("scm-generate", "Write the message for me", "sparkle")
            .tip("Write the message for me (G)")
            .disabled(!can)
            .on_click(cx.listener(|ch, _, _, cx| ch.generate(cx)));
        let long = (count > SUBJECT_MAX).then(|| {
            div()
                .text_size(tokens::TEXT_META)
                .text_color(c.err)
                .child(format!("{count}/{SUBJECT_MAX}"))
        });
        let picked = self.ticks.get(&self.chat).cloned().unwrap_or_default();
        let picked = ticks::picked_before(&picked, &ticks, self.halts());
        let small = |el: AnyElement| {
            div()
                .px(tokens::SPACE_12)
                .pb(tokens::SPACE_4)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .child(el)
        };
        boxed(c)
            .children(
                self.amend_line(c, cx)
                    .map(|l| l.px(tokens::SPACE_12).pt(tokens::SPACE_8)),
            )
            .child(
                div().min_h(px(60.)).px(tokens::SPACE_4).pt(tokens::SPACE_4).child(
                    Textarea::new(&self.message)
                        .appearance(false)
                        .text_size(tokens::TEXT_SMALL)
                        .line_height(tokens::LINE_BODY),
                ),
            )
            .children(help.map(small))
            .children(self.outside_line(c).map(|l| small(l.into_any_element())))
            .children(picked.map(|line| small(line.into_any_element())))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_8)
                    .pl(tokens::SPACE_8)
                    .pr(tokens::SPACE_8)
                    .pb(tokens::SPACE_8)
                    .child(write)
                    .child(div().flex_1())
                    .children(long)
                    .child(button),
            )
    }

    // The files staged outside the chat's folder that the commit takes too, by name in the tooltip.
    fn outside_line(&self, c: &Colors) -> Option<Stateful<Div>> {
        let line = div()
            .id("scm-also-commits")
            .text_color(c.fg_muted)
            .child(self.also_commits()?);
        let staged = self.staged_outside();
        Some(if staged.len() > 1 {
            line.tip(rules::some_names(staged))
        } else {
            line
        })
    }

    // Which commit the message in the box belongs to, with the way back.
    fn amend_line(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let a = self.amend.as_ref()?;
        let hash = a.hash.get(..7).unwrap_or(&a.hash);
        Some(
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_8)
                .text_size(tokens::TEXT_SMALL)
                .child(
                    div()
                        .id("scm-amends")
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(c.fg_muted)
                        .child("Changing the last commit")
                        .tip(format!("{hash} • {}", a.title)),
                )
                .child(
                    Button::new("scm-amend-cancel", "Cancel")
                        .quiet()
                        .tip("Cancel (Escape)")
                        .on_click(cx.listener(|ch, _, window, cx| ch.cancel_amend(window, cx))),
                ),
        )
    }

    // How the last write went, or what runs now, with the step that comes after it. The box tells of a push.
    fn note(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let doing = self.busy.and_then(rules::doing);
        let (line, ink, next) = if let Some(e) = &self.error {
            (e.line.clone(), c.err, e.next)
        } else if let Some(doing) = doing {
            (doing.to_owned(), c.fg_muted, None)
        } else if let Some((copy, back)) = self.undone.get(&self.chat) {
            let (line, _) = rules::undone_text(&copy.files, *back);
            (line, c.fg, Some(Next::BringBack))
        } else {
            (rules::done_text(self.done?), c.fg, None)
        };
        // A label this long would leave the line a narrow column, so it goes under the file names.
        let below = next == Some(Next::PullKeeping);
        let next = next.and_then(|next| {
            let (label, tip) = match next {
                Next::PullKeeping => (
                    "Pull & keep my changes",
                    "Set your changes aside, pull and put them back (U)",
                ),
                Next::Undo => ("Retry", "Try to undo the changes again"),
                Next::BringBack => {
                    let (copy, back) = self.undone.get(&self.chat)?;
                    let tip = if *back {
                        "Undo the changes again"
                    } else {
                        "Bring the changes back"
                    };
                    (rules::undone_text(&copy.files, *back).1, tip)
                }
            };
            Some(
                kit::button("scm-next", label, c)
                    .tip(tip)
                    .on_click(cx.listener(move |ch, _, _, cx| match next {
                        Next::PullKeeping => ch.pull(cx),
                        Next::Undo => {
                            let (files, all) = ch.undoing.get(&ch.chat).cloned().unwrap_or_default();
                            ch.undo(files, all, cx)
                        }
                        Next::BringBack => ch.bring_back(false, cx),
                    })),
            )
        });
        let (beside, under) = if below { (None, next) } else { (next, None) };
        let raw = self.error.as_ref().and_then(|e| e.raw.clone());
        let marked = self.error.as_ref().and_then(|e| e.marks.clone()).map(|m| {
            // The app opens no file outside the chat's folder.
            let go = (!m.file.starts_with("../")).then(|| {
                kit::button("scm-marked-line", format!("Go to line {}", m.line), c)
                    .on_click(cx.listener(move |ch, _, _, cx| ch.open_marked(m.clone(), cx)))
            });
            let anyway = kit::button("scm-marked-commit", "Commit anyway", c)
                .on_click(cx.listener(|ch, _, _, cx| ch.ask_marked(cx)));
            div()
                .flex()
                .gap(tokens::SPACE_8)
                .pt(tokens::SPACE_4)
                .children(go)
                .child(anyway)
        });
        Some(
            div()
                .flex()
                .flex_none()
                .flex_col()
                .gap(tokens::SPACE_4)
                .px(tokens::SPACE_4)
                .pb(tokens::SPACE_12)
                .text_size(tokens::TEXT_SMALL)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(tokens::SPACE_8)
                        .min_h(tokens::H_CONTROL)
                        .child(div().flex_1().min_w_0().text_color(ink).child(line))
                        .children(beside),
                )
                .children(raw.map(|raw| {
                    div()
                        .id("scm-error")
                        .max_h(px(160.))
                        .overflow_y_scroll()
                        .track_scroll(&self.error_scroll)
                        .restrict_scroll_to_axis()
                        .text_color(c.fg_muted)
                        .child(raw)
                }))
                .children(under.map(|b| div().flex().pt(tokens::SPACE_4).child(b)))
                .children(marked),
        )
    }

    // The copy of the user's changes from before a pull that clashed, once the files are solved.
    fn kept_line(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        self.left_over()?;
        let open = kit::button("scm-open-kept", "Open the copy", c)
            .tip("Open the copy (X)")
            .on_click(cx.listener(|ch, _, _, cx| ch.open_kept(cx)));
        Some(
            div()
                .flex()
                .flex_none()
                .flex_col()
                .gap(tokens::SPACE_4)
                .px(tokens::SPACE_4)
                .pb(tokens::SPACE_12)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg)
                .child("A copy of your changes from before the pull is kept.")
                .child(div().flex().child(open)),
        )
    }

    fn question(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let ask = self.ask.as_ref()?;
        let discards = matches!(ask.run, AskRun::Take(..) | AskRun::Abort);
        let dialog = dialog::dialog(
            "scm-ask",
            ask.title.clone(),
            ask.text.clone(),
            ask.action,
            cx.listener(|ch, _, _, cx| ch.confirm(cx)),
            cx.listener(|ch, _, _, cx| {
                ch.ask = None;
                cx.notify();
            }),
        );
        Some(if discards { dialog.deletes() } else { dialog })
    }

    // How many files, with a tick for all that show, what picks some of them and the lines they gained and lost.
    fn files_head(&self, rows: &[Row], ticks: &[Tick], keys: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let idle = self.busy.is_none();
        let me = cx.entity().downgrade();
        let all = Checkbox::new("scm-tick-all", "", mark_of(ticks::heading(ticks)))
            .disabled(!idle)
            .on_change(move |_, window, cx| {
                cx.stop_propagation();
                let _ = me.update(cx, |ch, cx| {
                    ch.focus.focus(window, cx);
                    ch.tick_all(cx);
                });
            });
        let (sift, paths) = (&self.beside.cards.sift, self.rows_paths());
        let text = sift.count_text(&paths);
        let every = self.ticks_of(&self.list());
        let goes = ticks::count(&every);
        let text = if goes == every.len() || self.halts() {
            text
        } else if sift.picks() {
            format!("{text}, {goes} ticked")
        } else {
            format!("{goes} of {text}")
        };
        // A press on it does not fold the list.
        let langs = sift.button("scm-langs", &paths, &self.sifting(cx)).map(|b| {
            div()
                .id("scm-langs-box")
                .flex_none()
                .child(b)
                .on_click(|_, _, cx| cx.stop_propagation())
        });
        let sum =
            |of: fn(&(usize, usize)) -> usize| rows.iter().filter_map(|r| self.lines.get(&r.file.path)).map(of).sum();
        let open = self.open;
        let head = div()
            .id("scm-files-head")
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_4)
            .h(ROW_H)
            .px(tokens::SPACE_8)
            .rounded(tokens::SPACE_6)
            .text_size(tokens::TEXT_META)
            .child(all)
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_muted)
                    .child(text),
            )
            .children(langs)
            .child(counts(sum(|l| l.0), sum(|l| l.1), c))
            .on_click(cx.listener(move |ch, _, _, cx| ch.fold(!open, cx)));
        // Folded, it is the row the keys stop at.
        if self.selected.as_ref().is_some_and(|p| p.is_empty()) {
            return self.reveal.mark(kit::picked(head, keys, c)).into_any_element();
        }
        head.into_any_element()
    }

    fn section(&self, keys: bool, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.list().is_empty() {
            return vec![];
        }
        let rows = self.listed();
        let idle = self.busy.is_none();
        let ticks = self.ticks_of(&rows);
        let mut out = vec![self.files_head(&rows, &ticks, keys, c, cx)];
        if !self.open {
            return out;
        }
        let line = self
            .beside
            .cards
            .sift
            .line("scm-sift", &self.rows_paths(), &self.sifting(cx));
        out.extend(line.map(|l| l.px(tokens::SPACE_8).pb(tokens::SPACE_4).into_any_element()));
        let files: Vec<_> = rows.iter().map(|r| &r.file).collect();
        if let Some(folder) = rules::crowded_folder(&files) {
            let ignore = folder.clone();
            out.push(
                div()
                    .flex_none()
                    .pl(tokens::SPACE_24)
                    .pr(tokens::SPACE_8)
                    .h(tokens::H_TREE)
                    .flex()
                    .items_center()
                    .text_color(c.fg_muted)
                    .child(format!("Most new files are in {folder}"))
                    .into_any_element(),
            );
            out.push(
                div()
                    .flex_none()
                    .flex()
                    .pl(tokens::SPACE_16)
                    .child(
                        Button::new("scm-ignore-folder", "Add folder to .gitignore")
                            .quiet()
                            .disabled(!idle)
                            .on_click(cx.listener(move |ch, _, _, cx| ch.post("ignore", vec![ignore.clone()], cx))),
                    )
                    .into_any_element(),
            );
        }
        let count = rows.len();
        let chosen = self.chosen();
        let row = cx.processor(move |ch, n: usize, window, cx| {
            let c = Theme::of(cx).c;
            let keys = ch.focus.is_focused(window);
            let on = chosen.as_ref() == Some(&rows[n].file.path);
            ch.row(n, &rows[n], ticks[n], on, keys, &c, cx).into_any_element()
        });
        out.push(rows_in_view(count, ROW_H, row).into_any_element());
        out
    }

    // The mark of a file in a stopped merge, else its tick.
    fn row_mark(&self, n: usize, r: &Row, tick: Tick, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let path = r.file.path.clone();
        if r.file.conflict && self.by_places() {
            let (mark, color) = if self.left_of(&path) == Some(0) {
                ("pass-filled", c.ok)
            } else {
                ("mark-failed", c.err)
            };
            return kit::icon(mark, tokens::ICON_ROW, color).flex_none().into_any_element();
        }
        let me = cx.entity().downgrade();
        Checkbox::new(("scm-tick", n), "", mark_of(tick))
            .disabled(self.busy.is_some())
            .on_change(move |_, window, cx| {
                cx.stop_propagation();
                let _ = me.update(cx, |ch, cx| {
                    ch.focus.focus(window, cx);
                    ch.choose(path.clone(), cx);
                    ch.tick(path.clone(), cx);
                });
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        n: usize,
        r: &Row,
        tick: Tick,
        on: bool,
        keys: bool,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let f = &r.file;
        let idle = self.busy.is_none();
        let name = f.path.rsplit('/').next().unwrap_or(&f.path);
        let all = self.status.iter().flat_map(|s| &s.files).map(|f| f.path.as_str());
        let (folder, twin) = rules::short_folder(&f.path, all);
        let torn = f.conflict;
        // What a half tick means takes the folder's place.
        let half = (tick == Tick::Half).then(|| self.status.as_ref().map(|s| ticks::half_text(&f.path, s)));
        let half = half.flatten().filter(|_| !torn);
        let (beside, twin) = match &half {
            Some(text) => (text.clone(), false),
            None => (folder, twin),
        };
        let (add, del) = self.lines_of(&f.path);
        let end = match f.status.as_str() {
            // Its mark says it.
            _ if torn && self.by_places() => div(),
            _ if torn => div().text_color(c.err).child(ticks::row_end(f, None)),
            "D" | "R" => div().text_color(c.fg_muted).child(ticks::row_end(f, None)),
            _ => counts(add, del, c),
        };
        let path = f.path.clone();
        let (new, deleted) = (matches!(f.status.as_str(), "?" | "A"), f.status == "D");
        let color = if new { c.ok } else { c.fg_strong };
        let ground = c.background_row_hover;
        let undoes = idle && self.can_undo().0.iter().any(|u| u.file.path == f.path);
        let menu_path = path.clone();
        let line = div()
            .id(("scm-row", n))
            .debug_selector({
                let path = path.clone();
                move || format!("scm-row-{path}")
            })
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(tokens::SPACE_6)
            .h(ROW_H)
            .px(tokens::SPACE_8)
            .rounded(tokens::SPACE_6)
            .text_size(tokens::TEXT_META)
            .whitespace_nowrap()
            .cursor_pointer()
            .when(on, |d| self.reveal.mark(d.bg(c.list_selected)))
            .when(on && keys && self.selected.is_some(), |d| {
                kit::at(d, Some(&self.focus), c)
            })
            .hover(move |d| d.bg(ground))
            .child(file_icon::icon(name, false, false))
            .child(
                div()
                    // A long name leaves room for the folder that tells it from its twin.
                    .map(|d| {
                        if twin {
                            d.min_w_0()
                        } else {
                            d.flex_none().max_w(relative(0.7))
                        }
                    })
                    .overflow_hidden()
                    .text_ellipsis()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .when(deleted, |d| d.line_through())
                    .child(name.to_owned()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis_middle()
                    .text_color(c.fg_muted)
                    .child(beside),
            )
            .child(end.flex_none())
            .tip(format!("{} • {}", f.path, rules::status_name(&rules::letter(f))))
            .on_click(cx.listener(move |ch, _, window, cx| {
                ch.focus.focus(window, cx);
                ch.open_file(path.clone(), cx);
            }));
        let me = cx.entity().downgrade();
        type Act = fn(&mut Changes, String, &mut Context<Changes>);
        let entry = |label: &'static str, on: bool, run: Act| {
            let (me, p) = (me.clone(), menu_path.clone());
            Entry::new(label, "", move |_, cx| {
                let _ = me.update(cx, |ch, cx| run(ch, p.clone(), cx));
            })
            .disabled(!on)
        };
        let mut entries = vec![entry("Open the file", !deleted, |ch, p, cx| {
            if ch.is_torn(&p) {
                return ch.open_torn(p, cx);
            }
            cx.emit(super::OpenFile { path: p, line: None });
        })];
        if torn {
            // Git is told that it is solved, after it was edited by hand.
            entries.push(entry("Mark as solved", idle, |ch, p, cx| ch.stage(vec![p], true, cx)));
        }
        entries.push(entry("Copy path", true, |_, p, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(p));
        }));
        if !torn {
            entries.push(hide_entry(&f.path, &self.sifting(cx)).apart());
        }
        if undoes {
            entries.push(entry("Undo the changes", idle, |ch, p, cx| ch.undo(vec![p], false, cx)).apart());
        }
        let row = div()
            .id(("scm-line", n))
            .w_full()
            .flex()
            .items_center()
            .gap(tokens::SPACE_4)
            .pl(tokens::SPACE_8)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_center()
                    .min_w(px(30.))
                    .child(self.row_mark(n, r, tick, c, cx)),
            )
            .child(line);
        menu::on_right_click(&format!("scm-row-{n}"), row, Rc::new(entries))
    }

    // The box, the files under it and how the last write went.
    fn left_el(&self, keys: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let files = self.section(keys, c, cx);
        let step = self.step(cx);
        let shown = match &self.next {
            Some(next) => step::commit_box(next, self.list().len(), self.left(), step.is_some()),
            None => CommitBox::Hidden,
        };
        // The last commit can be changed without a changed file.
        let shown = match shown {
            CommitBox::Hidden if self.amend.is_some() && !self.halts() => CommitBox::Main,
            shown => shown,
        };
        // Its button is the one that goes on while the last commit is changed.
        let step = step.filter(|_| self.amend.is_none());
        let also = self.also(cx);
        let commits = step.as_ref().is_some_and(|s| s.shows == Shows::Commits);
        let commits = self.next.as_ref().filter(|_| commits).map(|n| self.commits(n, c, cx));
        let step = if self.by_places() {
            Some(self.clash_box(c, cx))
        } else {
            step.map(|s| self.step_box(&s, c, cx))
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(LIST_W)
            .max_w(relative(0.45))
            .h_full()
            .children(self.unread().map(|e| {
                let retry = kit::button("scm-retry", "Try again", c).on_click(cx.listener(|s, _, _, cx| s.refresh(cx)));
                crate::theme::failed(cx, e, Some(retry), c)
                    .flex_none()
                    .mb(tokens::SPACE_12)
            }))
            .children(step)
            .children((shown != CommitBox::Hidden).then(|| self.commit_box(shown == CommitBox::Main, c, cx)))
            .children(also.map(|a| self.also_line(a, c, cx)))
            // What a write did moves nothing the pointer is on, as it stands over the list only.
            .children(self.note(c, cx))
            .children(self.kept_line(c, cx))
            .child(
                div()
                    .id("scm-files")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .pb(tokens::SPACE_8)
                    .overflow_y_scroll()
                    .track_scroll(&self.reveal.scroll)
                    .restrict_scroll_to_axis()
                    .children(commits)
                    .children(files),
            )
    }

    // Nothing was changed and there is nothing to tell.
    fn is_clean(&self, cx: &App) -> bool {
        self.next.is_some()
            && self.unread.is_none()
            && self.list().is_empty()
            && self.amend.is_none()
            && self.error.is_none()
            && self.done.is_none()
            && !self.undone.contains_key(&self.chat)
            && self.step(cx).is_none()
    }
}

impl Render for Changes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.committed) {
            // The list hears p for Push, and the box may be gone.
            if self.message.focus_handle(cx).is_focused(window) {
                self.focus.focus(window, cx);
            }
        }
        if let Some(Draft { text, keys }) = self.drafted.take() {
            let takes = match keys {
                Keys::Stay => false,
                Keys::End => self.focus.contains_focused(window, cx),
                Keys::Title => true,
            };
            self.message.update(cx, |m, cx| {
                let title = text.find('\n').filter(|_| keys == Keys::Title);
                let end = title.unwrap_or(text.len());
                m.set_value(text, window, cx);
                m.set_selected_range(end..end, cx);
                if takes {
                    m.focus(window, cx);
                }
            });
        }
        let c = Theme::of(cx).c;
        let form = self.form_el(&c, window, cx);
        let keys = self.focus.is_focused(window);
        let clash = self.by_places();
        let body = if self.is_clean(cx) {
            let text = "Files that a session or you change show here.";
            nothing("No changes", text, None, &c)
        } else {
            let beside = if clash {
                self.clash_el(&c, cx)
            } else {
                self.beside_el(&c, cx)
            };
            div()
                .flex()
                .size_full()
                .gap(tokens::SPACE_32)
                .px(tokens::SPACE_16)
                .pt(if clash { tokens::SPACE_12 } else { tokens::SPACE_8 })
                .child(self.left_el(keys, &c, cx))
                .child(div().flex_1().min_w_0().h_full().child(beside))
        };
        let tabs = (!clash).then(|| frame::tabs(0, |_, _, cx| cx.emit(ShowHistory { compare: false }), cx));
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|ch, _: &super::NextFile, _, cx| ch.step_row(1, cx)))
            .on_action(cx.listener(|ch, _: &super::PrevFile, _, cx| ch.step_row(-1, cx)))
            .on_action(cx.listener(Self::fold_list))
            .on_action(cx.listener(Self::open_list))
            .on_action(cx.listener(Self::show_diff))
            .on_action(cx.listener(Self::tick_file))
            .on_action(cx.listener(Self::undo_file))
            .on_action(cx.listener(Self::write_message))
            .on_action(cx.listener(|ch, _: &super::GenerateMessage, _, cx| ch.generate(cx)))
            .on_action(cx.listener(|ch, _: &super::CommitAndPush, _, cx| ch.commit_then(true, cx)))
            .on_action(cx.listener(|ch, _: &super::PushBranch, _, cx| ch.push(false, cx)))
            .on_action(cx.listener(|ch, _: &super::PullBranch, _, cx| ch.pull(cx)))
            .on_action(cx.listener(|_, _: &super::ViewHistory, _, cx| cx.emit(ShowHistory { compare: false })))
            .on_action(cx.listener(|ch, _: &super::KeepMine, _, cx| ch.take_picked("ours", ConflictSide::Ours, cx)))
            .on_action(
                cx.listener(|ch, _: &super::TakeTheirs, _, cx| ch.take_picked("theirs", ConflictSide::Theirs, cx)),
            )
            .on_action(cx.listener(Self::abort_or_amend))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(|ch, _: &super::OpenKept, _, cx| ch.open_kept(cx)))
            .on_action(cx.listener(|ch, _: &super::FinishStopped, _, cx| ch.end("continue", false, cx)))
            .on_action(cx.listener(|ch, _: &Escape, window, cx| ch.cancel_amend(window, cx)))
            .on_action(cx.listener(|ch, _: &NextChange, _, cx| ch.step_change(true, cx)))
            .on_action(cx.listener(|ch, _: &PreviousChange, _, cx| ch.step_change(false, cx)))
            .on_action(cx.listener(|ch, _: &super::PageUp, _, cx| ch.page_beside(false, cx)))
            .on_action(cx.listener(|ch, _: &super::PageDown, _, cx| ch.page_beside(true, cx)))
            .flex()
            .flex_col()
            .size_full()
            .text_size(tokens::TEXT_BODY)
            .child(self.head(&c, cx))
            .children(tabs)
            .child(div().flex_1().min_h_0().child(body))
            .children(self.question(cx))
            .children(form)
            .into_any_element()
    }
}
