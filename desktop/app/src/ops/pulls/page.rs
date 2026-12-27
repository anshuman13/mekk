// The page of the open pull request: where it is, the tabs with the button for the next step, and the questions over it.
use gpui_kit::component::input::Escape;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Banner, Breadcrumbs, Button, Choice, Choices, IconButton, Tone};

use super::list::mark;
use super::one::{Asks, Loaded, View};
use super::{OpenChat, Pulls, github};
use crate::diff::counts;
use crate::hub::board::bar::{bar_row, page_head};
use crate::ops::data::{PullAt, PullStep};
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, dialog, keys, kit, tokens};

actions!(pull_page, [Fix, PageUp, PageDown, GoOn, NextFile, PrevFile]);

pub const CONTEXT: &str = "PullPage";
pub const BARE: &str = "PullPage && !Input";
// What stays on screen of the page before.
const KEPT: Pixels = px(48.);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("f", Fix, Some(BARE)),
        KeyBinding::new("n", NextFile, Some(BARE)),
        KeyBinding::new("p", PrevFile, Some(BARE)),
        KeyBinding::new("pageup", PageUp, Some(BARE)),
        KeyBinding::new("pagedown", PageDown, Some(BARE)),
        KeyBinding::new("enter", GoOn, Some("PullPage && !Input && !Control")),
        KeyBinding::new("space", PageDown, Some("PullPage && !Input && !Control")),
        KeyBinding::new("shift-space", PageUp, Some("PullPage && !Input && !Control")),
    ]);
}

pub fn count_text(add: u64, del: u64) -> String {
    match (add, del) {
        (a, 0) => format!("+{a}"),
        (0, d) => format!("−{d}"),
        (a, d) => format!("+{a} −{d}"),
    }
}

// A box on the page, for what somebody wrote or what stands in the way.
pub fn raised(c: &Colors) -> Div {
    div()
        .px(tokens::SPACE_16)
        .py(tokens::SPACE_12)
        .rounded(tokens::R_CONTROL)
        .border_1()
        .border_color(c.border_card)
        .bg(c.background_lane_card)
}

impl Pulls {
    fn entry(
        &self,
        label: &'static str,
        icon: &'static str,
        act: fn(&mut Self, &mut Context<Self>),
        cx: &Context<Self>,
    ) -> Entry {
        let go = on(cx, move |p, _, cx| act(p, cx));
        Entry::new(label, icon, move |window, cx| go(window, cx))
    }

    // Opens the page of it on GitHub, or copies its address.
    fn url_entries(&self, d: &Loaded) -> [Entry; 2] {
        let (url, copied) = (d.detail.url.clone(), d.detail.url.clone());
        [
            Entry::new("Copy link", "link", move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
            }),
            Entry::new("Open on GitHub", "link-external", move |_, cx| cx.open_url(&url)),
        ]
    }

    fn menu(&self, d: &Loaded, cx: &Context<Self>) -> Vec<Entry> {
        let r = &self.one.review;
        let mut out: Vec<Entry> = self.url_entries(d).into();
        if !self.one.is_open() {
            return out;
        }
        let busy = r.newer.is_some() || self.one.coming.is_some() || self.one.sending;
        if r.mine {
            let edit = {
                let go = on(cx, |p, window, cx| p.edit(window, cx));
                Entry::new("Edit title and text", "edit", move |window, cx| go(window, cx))
            };
            out.push(edit.apart());
        }
        let branch = self.entry(
            "Open the branch in a new session",
            "git-branch",
            |p, cx| p.start(Asks::Open, cx),
            cx,
        );
        let branch = branch.disabled(self.one.starting.is_some());
        out.push(if r.mine { branch } else { branch.apart() });
        out.push(self.entry("Ask the agent to review", "sparkle", Self::ask_agent, cx));
        let ready = d.detail.stand.step == PullStep::Ready;
        let sent = r.sent.as_ref().is_some_and(|s| s.sha == r.sha);
        if !r.mine && !sent && r.approve.is_some() {
            let approve = |p: &mut Self, cx: &mut Context<Self>| {
                p.one.asks = Some(p.sha());
                cx.notify();
            };
            out.push(
                self.entry("Approve without reading", "check", approve, cx)
                    .disabled(busy),
            );
        }
        // The button merges it when nothing stands in the way.
        if !(ready && self.can_merge()) {
            let label = if r.merge.as_ref().is_some_and(|m| m.stops) || !ready {
                "Merge anyway"
            } else {
                "Merge"
            };
            out.push(self.entry(label, "pull-merged", Self::ask_merge, cx).disabled(busy));
        }
        if r.mine {
            let close = |p: &mut Self, cx: &mut Context<Self>| {
                p.one.closing = true;
                cx.notify();
            };
            out.push(
                self.entry("Close pull request", "circle-slash", close, cx)
                    .apart()
                    .danger(),
            );
        }
        out
    }

    fn head(&self, at: &PullAt, d: Option<&Loaded>, c: &Colors, cx: &Context<Self>) -> Div {
        let row = self.row_of(at);
        let title = d.map(|d| d.detail.title.clone()).or(row.map(|p| p.title.clone()));
        let state = d
            .map(|d| d.detail.state.as_str())
            .or(row.and_then(|p| p.state.as_deref()));
        let (icon, color) = mark(state, c);
        let path = Breadcrumbs::new("pull-path")
            .step("Pull requests", on(cx, |p, window, cx| p.to_list(window, cx)))
            .here(title.unwrap_or_else(|| format!("#{}", at.number)));
        let sums = d.map(|d| {
            let files = &d.detail.files;
            let add: u64 = files.iter().map(|f| f.additions).sum();
            counts(add as usize, files.iter().map(|f| f.deletions).sum::<u64>() as usize, c)
        });
        let place = row.map_or_else(
            || at.dir.rsplit('/').next().unwrap_or_default().to_owned(),
            |p| p.project.clone(),
        );
        let github = d.map(|d| {
            let url = d.detail.url.clone();
            let hover = c.fg;
            div()
                .id("pull-github")
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens::SPACE_6)
                .h(tokens::H_CONTROL)
                .px(tokens::SPACE_8)
                .font_family(tokens::FONT_CODE)
                .text_size(tokens::TEXT_META)
                .font_weight(FontWeight::NORMAL)
                .text_color(c.fg_muted)
                .cursor_pointer()
                .hover(move |d| d.text_color(hover))
                .child(kit::icon("pull-request", tokens::ICON, c.fg_muted))
                .child(format!("{place}#{}", at.number))
                .on_click(move |_, _, cx| cx.open_url(&url))
        });
        let link = d.map(|d| {
            let url = d.detail.url.clone();
            IconButton::new("pull-link", "Copy link", "link")
                .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(url.clone())))
        });
        page_head(c)
            .child(kit::icon(icon, tokens::ICON, color).flex_none())
            .child(div().min_w_0().child(path))
            .children(sums)
            .children(d.map(|d| menu::more("pull-more", self.menu(d, cx))))
            .child(div().flex_1())
            .children(github)
            .children(link)
    }

    // The session that made it, else the branch in a new one.
    fn session_button(&self, cx: &Context<Self>) -> IconButton {
        match self.maker(cx) {
            Some(id) => IconButton::new("pull-session", "Open the session that made it", "comment")
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenChat(id.clone())))),
            None => IconButton::new("pull-session", "Open the branch in a new session", "comment")
                .disabled(self.one.starting.is_some())
                .on_click(cx.listener(|p, _, _, cx| p.start(Asks::Open, cx))),
        }
        .round()
    }

    fn tabs(&self, d: &Loaded, cx: &Context<Self>) -> Div {
        let me = cx.weak_entity();
        let tabs = [Choice::new("Overview"), Choice::new("Diff").count(d.detail.files.len())];
        let at = usize::from(self.one.view == View::Diff);
        let tabs = Choices::pills("pull-tabs", "Parts", tabs, at).on_pick(move |i, window, cx| {
            let view = if *i == 1 { View::Diff } else { View::Overview };
            let _ = me.update(cx, |p, cx| p.go(view, window, cx));
        });
        bar_row()
            .pl(tokens::SPACE_16)
            .child(tabs)
            .child(div().flex_1())
            .children(self.next_step(d, cx))
            .child(self.session_button(cx))
    }

    // Why the last press did nothing, the folder that is made, and that there are newer commits.
    fn banners(&self, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let refused = self.one.refused.clone().map(|e| {
            let banner = Banner::new("pull-refused", Tone::Err, e.clone());
            // GitHub's page has the people who can review it.
            let url = self.one.loaded().map(|d| d.detail.url.clone());
            let banner = match url.filter(|_| github::lacks_review(&e)) {
                Some(url) => banner.button(
                    Button::new("pull-ask-somebody", "Ask somebody").on_click(move |_, _, cx| cx.open_url(&url)),
                ),
                None => banner,
            };
            banner.on_close(cx.listener(|p, _, _, cx| {
                p.one.refused = None;
                cx.notify();
            }))
        });
        let starts = self.one.starting.as_ref().map(|(asks, _)| {
            let text = match asks {
                Asks::Fix => "Reading what failed",
                Asks::Solve => "Getting the branch ready",
                Asks::SolveSelf => "Getting the newest into the branch",
                Asks::Open => "Making a folder for the branch",
            };
            Banner::new("pull-starting", Tone::Neutral, text)
        });
        let newer = self.one.review.newer.as_ref().map(|n| n.text.clone());
        let newer = newer.or_else(|| self.one.coming.as_ref().map(|_| "There are newer commits".to_owned()));
        let newer = newer.map(|text| {
            Banner::new("pull-newer", Tone::Neutral, text).button(
                Button::new("pull-read-new", "Read the new changes")
                    .on_click(cx.listener(|p, _, _, cx| p.read_new(cx))),
            )
        });
        let all: Vec<_> = refused.into_iter().chain(starts).chain(newer).collect();
        (!all.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(tokens::SPACE_8)
                .px(tokens::SPACE_16)
                .pb(tokens::SPACE_12)
                .text_color(c.fg)
                .children(all)
        })
    }

    fn none_yet(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let page = div().p(tokens::SPACE_24);
        let Some(Err(e)) = &self.one.got else {
            return page.child(kit::loading("pull-loading", 4));
        };
        let retry = kit::button("pull-retry", "Try again", c)
            .debug_selector(|| "pull-retry".into())
            .on_click(cx.listener(|p, _, _, cx| p.read_one(cx)));
        page.child(crate::theme::failed(
            cx,
            format!("The pull request did not load: {e}"),
            Some(retry),
            c,
        ))
    }

    // Enter goes on with what the page is for, and never sends something.
    fn go_on(&mut self, _: &GoOn, window: &mut Window, cx: &mut Context<Self>) {
        if !self.page_focus.is_focused(window) {
            return cx.propagate();
        }
        if self.one.review.newer.is_some() || self.one.coming.is_some() {
            self.read_new(cx);
        } else if self.one.view == View::Overview {
            self.go(View::Diff, window, cx);
        } else if self.one.is_open() && !self.one.review.mine {
            self.open_review(window, cx);
        }
    }

    fn scroll_page(&self, down: bool, cx: &mut Context<Self>) {
        if self.one.view == View::Diff {
            self.one.cards.page(down);
            return cx.notify();
        }
        let scroll = self.page_scroll.show(&self.scroll_name(), true);
        let (at, step) = (scroll.offset(), scroll.bounds().size.height - KEPT);
        let y = at.y - if down { step } else { -step };
        scroll.set_offset(point(at.x, y.clamp(-scroll.max_offset().y, px(0.))));
        cx.notify();
    }

    fn question(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if self.one.merging.is_some() {
            return self.merge_el(cx).map(IntoElement::into_any_element);
        }
        if self.one.closing {
            let close = |p: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                p.one.closing = false;
                cx.notify();
            };
            let yes = cx.listener(|p, _, _, cx| {
                p.one.closing = false;
                let done = |p: &mut Self, got: Result<(), String>, cx: &mut Context<Self>| {
                    p.one.refused = got.err();
                    p.read_list(true, cx);
                };
                p.act("close", serde_json::json!({}), done, cx);
            });
            let text = "It is not merged. It can be opened again on GitHub.";
            let ask = dialog::dialog(
                "pull-close",
                "Close this pull request?",
                text,
                "Close it",
                yes,
                cx.listener(close),
            );
            return Some(ask.deletes().into_any_element());
        }
        if let Some(ask) = self.one.review.approve.as_ref().filter(|_| self.one.asks.is_some()) {
            let yes = cx.listener(|p, _, window, cx| p.approve_unread(window, cx));
            let no = cx.listener(|p, _, _, cx| {
                p.one.asks = None;
                cx.notify();
            });
            let ask = dialog::dialog("pull-ask", ask.title.clone(), ask.text.clone(), "Approve", yes, no);
            // Cancel is the filled button.
            return Some(ask.for_good().into_any_element());
        }
        if self.one.reviewing {
            return Some(self.review_el(cx).into_any_element());
        }
        self.edit_el(cx).map(IntoElement::into_any_element)
    }

    pub(super) fn page_el(&mut self, at: &PullAt, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        let loaded = self.one.loaded().cloned();
        let head = self.head(at, loaded.as_deref(), &c, cx);
        let banners = self.banners(&c, cx);
        let question = self.question(cx);
        let root = div().id("pull-page");
        let root = match &loaded {
            Some(d) if self.one.view == View::Diff => {
                let (tabs, body) = (self.tabs(d, cx), self.diff_el(d, &c, cx));
                keys::over(root, CONTEXT, None)
                    .track_focus(&self.page_focus)
                    .child(head)
                    .child(tabs)
                    .children(banners)
                    .child(div().flex_1().min_h_0().child(body))
            }
            _ => {
                let tabs = loaded.as_ref().map(|d| self.tabs(d, cx));
                let body = match &loaded {
                    Some(d) => self.overview_el(d, &c, window, cx),
                    None => self.none_yet(&c, cx),
                };
                let scroll = self.page_scroll.show(&self.scroll_name(), self.one.got.is_some());
                let page = div()
                    .id("pull-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(scroll)
                    .child(body);
                keys::over_own(root, CONTEXT, scroll, &self.page_focus)
                    .child(head)
                    .children(tabs)
                    .children(banners)
                    .child(page)
            }
        };
        root.on_action(cx.listener(Self::back))
            .on_action(cx.listener(|p, _: &Escape, window, cx| {
                if p.one.field.is_some() {
                    p.close_field(window, cx);
                } else {
                    // The keys go from the text to the page.
                    p.page_focus.focus(window, cx);
                }
            }))
            .on_action(cx.listener(Self::go_on))
            .on_action(cx.listener(|p, _: &Fix, _, cx| p.fix_failed(cx)))
            .on_action(cx.listener(|p, _: &NextFile, _, cx| p.step_file(1, cx)))
            .on_action(cx.listener(|p, _: &PrevFile, _, cx| p.step_file(-1, cx)))
            .on_action(cx.listener(|p, _: &PageUp, _, cx| p.scroll_page(false, cx)))
            .on_action(cx.listener(|p, _: &PageDown, _, cx| p.scroll_page(true, cx)))
            .flex()
            .flex_col()
            .size_full()
            .children(question)
    }
}
