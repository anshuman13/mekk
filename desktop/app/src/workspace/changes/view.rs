// The Source Control pane: the title with its menu, the branch, the box that says what comes next, the commit's message
// with its button, then the changed files with a tick on each that goes in.
use std::rc::Rc;

use crate::theme::kit::Tip as _;
use gpui_kit::component::input::{Escape, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Checkbox};

use super::rules::{self, Next, SUBJECT_MAX};
use super::step::{self, CommitBox, Shows};
use super::ticks::{self, Row, Tick};
use super::{
    AskRun, CONTEXT, Changes, Draft, Keys, NextChange, OpenDiff, PreviousChange, ShowCopies, ShowHistory, StepDiff,
};
use crate::sidebar::parts;
use crate::theme::Colors;
use crate::theme::dialog::Dialog;
use crate::theme::in_view::rows_in_view;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, dialog, file_icon, kit, tokens};
use crate::workspace::files::OpenFile;

fn icon(name: &str, color: Hsla) -> Svg {
    kit::icon(name, tokens::ICON_ROW, color)
}

// A 22px icon button; `on` false greys it out and drops the click.
fn act(id: impl Into<ElementId>, name: &str, on: bool, c: &Colors) -> Stateful<Div> {
    if on {
        parts::act(id, name, c)
    } else {
        parts::act_off(id, name, c)
    }
}

// What a checkbox shows for it.
fn mark_of(tick: Tick) -> Option<bool> {
    match tick {
        Tick::On => Some(true),
        Tick::Off => Some(false),
        Tick::Half => None,
    }
}

impl Changes {
    fn title_row(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let me = cx.entity().downgrade();
        let idle = self.busy.is_none();
        let halted = self.halts();
        let amend = self.amend.is_some();
        let why = self.last.blocked.filter(|_| !amend);
        let git = self.next.as_ref().is_some_and(|n| n.git);
        let remote = self.next.as_ref().is_some_and(|n| n.remote);
        let pushing = self.pushing().is_some();
        let undoes = !self.can_undo().0.is_empty();
        parts::title("Source control", c)
            .child(div().flex_1())
            .child(menu::more_small("scm-more", {
                type Run = fn(&mut Changes, &mut Context<Changes>);
                let entry = |label: &'static str, icon: &'static str, key: &'static str, on: bool, act: Run| {
                    let me = me.clone();
                    Entry::new(label, icon, move |_, cx| {
                        let _ = me.update(cx, act);
                    })
                    .note(key)
                    .disabled(!on)
                };
                let amends = idle && git && !halted && why.is_none();
                let pulls = idle && remote && !halted && !pushing;
                vec![
                    entry("Get the newest", "repo-pull", "U", pulls, Changes::pull),
                    entry("Change the last commit", "edit", "A", amends, |ch, cx| {
                        if ch.amend.is_some() {
                            ch.end_amend(cx);
                        } else {
                            ch.start_amend(cx);
                        }
                    })
                    .on(amend)
                    .about(why.unwrap_or_default()),
                    entry("Commits", "history", "H", git, |_, cx| cx.emit(ShowHistory)),
                    entry("Kept copies", "archive", "", true, |_, cx| cx.emit(ShowCopies(None))),
                    entry("Refresh", "refresh", "", true, Changes::refresh),
                    entry("Undo all", "discard", "", idle && undoes, Changes::ask_undo_all).apart(),
                ]
            }))
    }

    // The branch, which opens the history.
    fn branch_row(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let branch = self.status.as_ref().map(|s| s.branch.clone())?;
        self.next.as_ref().filter(|n| n.git)?;
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(tokens::H_CONTROL)
                .pl(tokens::SPACE_12 - tokens::SPACE_2)
                .pr(tokens::SPACE_8)
                .child(
                    div()
                        .id("scm-branch")
                        .flex()
                        .min_w_0()
                        .items_center()
                        .gap(tokens::SPACE_4)
                        .h(tokens::H_PILL)
                        .px(tokens::SPACE_2)
                        .rounded(tokens::R_CONTROL)
                        .cursor_pointer()
                        .hover(|d| d.bg(c.list_hover))
                        .child(icon("source-control", c.fg_muted))
                        .child(div().truncate().text_color(c.fg).child(if branch.is_empty() {
                            "No branch".into()
                        } else {
                            branch
                        }))
                        .tip(rules::fetched_text(self.last_fetch, crate::time::now_ms() as f64))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ShowHistory))),
                ),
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
        let label = if amend {
            ticks::amend_label(&ticks, outside)
        } else {
            ticks::commit_label(&ticks, outside)
        };
        // Any failure has the same way out, so git's or the model's own text is in the tooltip.
        let failed = self.unwritten.clone().map(|e| {
            div()
                .id("scm-unwritten")
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.err)
                .child("The message could not be written. Write it yourself, or try again.")
                .tip(e)
                .into_any_element()
        });
        let help = if writing {
            let line = div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted);
            Some(line.child("Writing it from your changes…").into_any_element())
        } else {
            failed
        };
        let message = div()
            .relative()
            .rounded(tokens::R_CONTROL)
            .border_1()
            .border_color(c.border_card)
            .pl(tokens::SPACE_6)
            .pr(tokens::SPACE_24)
            .py(tokens::SPACE_4)
            .child(
                Textarea::new(&self.message)
                    .appearance(false)
                    .text_size(tokens::TEXT_BODY)
                    .line_height(tokens::LINE_BODY),
            )
            .child(
                div().absolute().top(tokens::SPACE_2).right(tokens::SPACE_2).child(
                    act("scm-generate", if writing { "loading" } else { "sparkle" }, can, c)
                        .tip("Write the message (G)")
                        .when(can, |d| d.on_click(cx.listener(|ch, _, _, cx| ch.generate(cx)))),
                ),
            )
            .when(count > SUBJECT_MAX, |d| {
                d.child(
                    div()
                        .absolute()
                        .right(tokens::SPACE_4)
                        .bottom(tokens::SPACE_2)
                        .text_size(tokens::TEXT_SMALL)
                        .text_color(c.err)
                        .child(format!("{count}/{SUBJECT_MAX}")),
                )
            });
        let mut button = Button::new("scm-commit", label)
            .tip("Commit (⌘Enter), commit and push (⇧⌘Enter)")
            .disabled(!can)
            .on_click(cx.listener(|ch, _, _, cx| ch.commit(cx)));
        if main && !writing {
            button = button.primary();
        }
        let picked = self.ticks.get(&self.chat).cloned().unwrap_or_default();
        let picked = ticks::picked_before(&picked, &ticks, self.halts());
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(tokens::SPACE_6)
            .px(tokens::SPACE_12)
            .pt(tokens::SPACE_4)
            .pb(tokens::SPACE_8)
            .children(self.amend_line(c, cx))
            .child(
                div()
                    .text_size(tokens::TEXT_SMALL)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg)
                    .child("What you changed"),
            )
            .child(message)
            .children(help)
            .child(div().flex().pt(tokens::SPACE_2).child(button))
            .children(self.outside_line(c))
            .children(picked.map(|line| div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted).child(line)))
    }

    // The files staged outside the chat's folder that the commit takes too, by name in the tooltip.
    fn outside_line(&self, c: &Colors) -> Option<Stateful<Div>> {
        let line = div()
            .id("scm-also-commits")
            .text_size(tokens::TEXT_SMALL)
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
                .child(
                    div()
                        .id("scm-amends")
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(c.fg)
                        .child("Changing the last commit")
                        .tip(format!("{hash} • {}", a.title)),
                )
                .child(
                    kit::button("scm-amend-cancel", "Cancel", c)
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
                .px(tokens::SPACE_12)
                .py(tokens::SPACE_6)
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
                .px(tokens::SPACE_12)
                .py(tokens::SPACE_6)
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

    fn section(&self, keys: bool, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rows = self.list();
        if rows.is_empty() {
            return vec![];
        }
        let idle = self.busy.is_none();
        let open = self.open;
        let ticks = self.ticks_of(&rows);
        let me = cx.entity().downgrade();
        let all = Checkbox::new("scm-tick-all", "", mark_of(ticks::heading(&ticks)))
            .disabled(!idle)
            .on_change(move |_, window, cx| {
                cx.stop_propagation();
                let _ = me.update(cx, |ch, cx| {
                    ch.focus.focus(window, cx);
                    ch.tick_all(cx);
                });
            });
        let mut header = parts::section("scm-files-head", "Files", Some(open), c)
            .on_click(cx.listener(move |ch, _, _, cx| ch.fold(!open, cx)))
            .child(parts::count_pill(rows.len(), c))
            .child(all);
        // Folded, it is the row the keys stop at.
        if self.selected.as_ref().is_some_and(|p| p.is_empty()) {
            header = self.reveal.mark(kit::picked(header, keys, c));
        }
        let mut out = vec![header.into_any_element()];
        if !open {
            return out;
        }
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
        let row = cx.processor(move |ch, n: usize, window, cx| {
            let c = Theme::of(cx).c;
            let keys = ch.focus.is_focused(window);
            ch.row(n, &rows[n], ticks[n], keys, &c, cx).into_any_element()
        });
        out.push(rows_in_view(count, tokens::H_TREE, row).into_any_element());
        out
    }

    fn row(
        &self,
        n: usize,
        r: &Row,
        tick: Tick,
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
        let half = half.flatten();
        // The narrow row has no room for its lines too.
        let end = (torn || half.is_none()).then(|| ticks::row_end(f, self.lines.get(&f.path).copied()));
        let (beside, twin) = match half {
            Some(text) => (text, false),
            None => (folder, twin),
        };
        let group: SharedString = format!("scm-row-{n}").into();
        let on = self.selected.as_ref() == Some(&f.path);
        let mark = if keys { c.list_focus_selected } else { c.list_selected };
        let path = f.path.clone();
        let deleted = f.status == "D";
        let sides = torn && self.stopped.is_some_and(|s| s.sides);
        let undoes = idle && self.can_undo().0.iter().any(|u| u.file.path == f.path);
        let me = cx.entity().downgrade();
        let ticks = {
            let (me, path) = (me.clone(), path.clone());
            Checkbox::new(("scm-tick", n), "", mark_of(tick))
                .disabled(!idle)
                .on_change(move |_, window, cx| {
                    cx.stop_propagation();
                    let _ = me.update(cx, |ch, cx| {
                        ch.focus.focus(window, cx);
                        ch.selected = Some(path.clone());
                        ch.tick(path.clone(), cx);
                    });
                })
        };
        let hover_acts = {
            let (open, gone) = (path.clone(), path.clone());
            // Over the end of the row, which has the room until the pointer comes.
            div()
                .absolute()
                .top_0()
                .right(tokens::SPACE_8)
                .h_full()
                .flex()
                .items_center()
                .bg(if on { mark } else { c.list_hover })
                .invisible()
                .group_hover(group.clone(), |s| s.visible())
                .when(!deleted, |d| {
                    d.child(
                        act(("scm-open", n), "go-to-file", true, c)
                            .tip("Open File")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                cx.emit(OpenFile {
                                    path: open.clone(),
                                    line: None,
                                })
                            })),
                    )
                })
                .when(undoes, |d| {
                    d.child(
                        act(("scm-undo", n), "discard", idle, c)
                            .tip("Undo Changes (Delete)")
                            .on_click(cx.listener(move |ch, _, _, cx| {
                                cx.stop_propagation();
                                ch.undo(vec![gone.clone()], false, cx)
                            })),
                    )
                })
        };
        let menu_path = path.clone();
        let row = div()
            .id(("scm-row", n))
            .group(group)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(tokens::H_TREE)
            .pl(tokens::SPACE_12)
            .pr(tokens::SPACE_12)
            .whitespace_nowrap()
            .cursor_pointer()
            .when(on, |d| self.reveal.mark(kit::picked(d, keys, c)))
            .when(!on, |d| d.hover(|d| d.bg(c.list_hover)))
            .child(ticks)
            .child(file_icon::icon(name, false, false))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_baseline()
                    .gap(tokens::SPACE_6)
                    .px(tokens::SPACE_6)
                    .overflow_hidden()
                    .child(
                        div()
                            // A long name leaves room for the folder that tells it from its twin.
                            .map(|d| if twin { d.min_w_0() } else { d.flex_none().max_w_full() })
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_color(c.fg)
                            .when(deleted, |d| d.line_through())
                            .child(name.to_owned()),
                    )
                    .child(
                        div()
                            .map(|d| {
                                if twin {
                                    d.flex_none().max_w(relative(0.6))
                                } else {
                                    d.min_w_0()
                                }
                            })
                            .overflow_hidden()
                            .text_ellipsis_middle()
                            .text_size(tokens::TEXT_SMALL)
                            .text_color(c.fg_muted)
                            .child(beside),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(if torn { c.err } else { c.fg_muted })
                    .children(end),
            )
            .child(hover_acts)
            .tip(format!("{} • {}", f.path, rules::status_name(&rules::letter(f))))
            .on_click(cx.listener(move |ch, _, _, cx| {
                ch.selected = Some(path.clone());
                cx.notify();
                if torn {
                    return ch.open_torn(path.clone(), cx);
                }
                cx.emit(OpenDiff {
                    path: path.clone(),
                    stay: false,
                });
            }));
        type Act = fn(&mut Changes, String, &mut Context<Changes>);
        let entry = |label: &'static str, on: bool, run: Act| {
            let (me, p) = (me.clone(), menu_path.clone());
            Entry::new(label, "", move |_, cx| {
                let _ = me.update(cx, |ch, cx| run(ch, p.clone(), cx));
            })
            .disabled(!on)
        };
        let mut entries = vec![
            entry("Open Changes", true, |ch, p, cx| {
                ch.selected = Some(p.clone());
                cx.emit(OpenDiff { path: p, stay: false });
            }),
            entry("Open File", true, |ch, p, cx| {
                if ch.is_torn(&p) {
                    return ch.open_torn(p, cx);
                }
                cx.emit(OpenFile { path: p, line: None });
            }),
        ];
        if sides {
            let mine = entry("Keep mine", idle, |ch, p, cx| ch.take(p, "ours", false, cx));
            let theirs = entry("Take theirs", idle, |ch, p, cx| ch.take(p, "theirs", false, cx));
            entries.extend([mine.note("M").apart(), theirs.note("T")]);
        }
        entries.push(entry("Copy Relative Path", idle, |_, p, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(p));
        }));
        if undoes {
            entries.push(entry("Undo Changes", idle, |ch, p, cx| ch.undo(vec![p], false, cx)).apart());
        }
        menu::on_right_click(&format!("scm-row-{n}"), row, Rc::new(entries))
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
        if let Some(form) = self.form_pane(&c, window, cx) {
            return form
                .flex()
                .flex_col()
                .size_full()
                .text_size(tokens::TEXT_BODY)
                .into_any_element();
        }
        let keys = self.focus.is_focused(window);
        let files = self.section(keys, &c, cx);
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
        // They can be more than the pane has room for, so they scroll in the place of the files.
        let commits = step.as_ref().is_some_and(|s| s.shows == Shows::Commits);
        let commits = self.next.as_ref().filter(|_| commits).map(|n| self.commits(n, &c, cx));
        let empty = files.is_empty() && step.is_none() && shown == CommitBox::Hidden && self.next.is_some();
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
            .on_action(cx.listener(|_, _: &super::ViewHistory, _, cx| cx.emit(ShowHistory)))
            .on_action(cx.listener(|ch, _: &super::KeepMine, _, cx| ch.take_picked("ours", cx)))
            .on_action(cx.listener(|ch, _: &super::TakeTheirs, _, cx| ch.take_picked("theirs", cx)))
            .on_action(cx.listener(Self::abort_or_amend))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(|ch, _: &super::OpenKept, _, cx| ch.open_kept(cx)))
            .on_action(cx.listener(|ch, _: &super::FinishStopped, _, cx| ch.end("continue", false, cx)))
            .on_action(cx.listener(|ch, _: &Escape, window, cx| ch.cancel_amend(window, cx)))
            .on_action(cx.listener(|_, _: &NextChange, _, cx| cx.emit(StepDiff(true))))
            .on_action(cx.listener(|_, _: &PreviousChange, _, cx| cx.emit(StepDiff(false))))
            .flex()
            .flex_col()
            .size_full()
            .text_size(tokens::TEXT_BODY)
            .child(self.title_row(&c, cx))
            .children(self.branch_row(&c, cx))
            .children(self.unread().map(|e| {
                let retry = kit::button("scm-retry", "Retry", &c).on_click(cx.listener(|s, _, _, cx| s.refresh(cx)));
                crate::theme::failed(cx, e, Some(retry), &c)
                    .flex_none()
                    .m(tokens::SPACE_8)
            }))
            .children(step.map(|s| self.step_box(&s, &c, cx)))
            .children((shown != CommitBox::Hidden).then(|| self.commit_box(shown == CommitBox::Main, &c, cx)))
            .children(also.map(|a| self.also_line(a, &c, cx)))
            .children(self.question(cx))
            .child(
                div()
                    .id("scm-files")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .pt(tokens::SPACE_12)
                    .pb(tokens::SPACE_8)
                    .overflow_y_scroll()
                    .track_scroll(&self.reveal.scroll)
                    .restrict_scroll_to_axis()
                    .children(commits)
                    .children(files)
                    .when(empty, |d| {
                        d.child(
                            div()
                                .px(tokens::SPACE_12)
                                .text_size(tokens::TEXT_SMALL)
                                .text_color(c.fg_muted)
                                .child("No changes"),
                        )
                    }),
            )
            // Under the files, so a note does not move the buttons the pointer is on.
            .children(self.kept_line(&c, cx))
            .children(self.note(&c, cx))
            .into_any_element()
    }
}
