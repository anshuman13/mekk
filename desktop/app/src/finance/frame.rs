// The page around every part of Finance: where you are, the menu, the eye, the tabs of the first pages and the line about
// what did not load.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Breadcrumbs, Choices, IconButton};

use super::personal::edit::Form;
use super::personal::overview::PAGES as MY_PAGES;
use super::portfolio::PAGES;
use super::rules::{SyncFailure, VIEWS};
use super::view::{chevron, line, link, named};
use super::{CONTEXT, Finance};
use crate::pane;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Theme, keys, kit, tokens};

const COLUMN_W: Pixels = px(862.);

fn label(list: &[(&'static str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|p| p.0 == id).map_or("", |p| p.1)
}

impl Finance {
    // The one row in place of hidden amounts.
    pub fn hidden_el(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let row = line("fn-hidden")
            .child(named("Amounts are hidden", None, &c))
            .child(super::view::value("Show", &c))
            .child(chevron(&c));
        let row = link(row, &c, cx).on_click(cx.listener(|f, _, _, cx| f.set_mine(true, cx)));
        super::view::rows([row.into_any_element()], &c).into_any_element()
    }

    pub(super) fn syncing(&self) -> bool {
        self.data.data.as_ref().is_some_and(|d| d.syncing) || self.world.data.as_ref().is_some_and(|w| w.syncing)
    }

    // A failed sync, over the page whose numbers are old because of it. Why it failed is in the tooltip.
    fn sync_failed_el(&self, f: SyncFailure, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let again =
            (!self.syncing()).then(|| pane::button("fn-sync-again", "Sync now", cx, |f, _, cx| f.sync(cx)).quiet());
        div()
            .id("fn-sync-failed")
            .flex_none()
            .child(pane::failed(crate::theme::reason(cx, f.text), again, &c))
            .tip(f.why)
            .into_any_element()
    }

    // A load that failed: the error and Retry.
    pub(super) fn failed(&self, e: String, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let retry = kit::button("fn-retry", "Retry", &c).on_click(cx.listener(|f, _, _, cx| f.load(cx)));
        crate::theme::failed(cx, e, Some(retry), &c)
    }

    fn more_entries(&self, cx: &mut Context<Self>) -> Vec<Entry> {
        let syncing = self.syncing();
        let act = |label: &str, icon, run: fn(&mut Finance, &mut Context<Finance>)| {
            let finance = cx.entity();
            Entry::new(label.to_owned(), icon, move |_, cx| finance.update(cx, run))
        };
        vec![
            act("Add a statement", "add", Finance::open_statement),
            act(if syncing { "Syncing" } else { "Sync now" }, "sync", Finance::sync).disabled(syncing),
            act("Ask an agent", "comment", Finance::ask),
        ]
    }

    // The pages over this one, each with the way back to it, and the name of this one.
    fn way_el(&self, cx: &mut Context<Self>) -> Option<Breadcrumbs> {
        let (view, page) = (self.view, self.page);
        let mut steps = vec!["Finance"];
        if page.is_some() || self.detail.is_some() {
            if view != "overview" {
                steps.push(label(&VIEWS, view));
            }
            if matches!(page, Some("account" | "statement")) {
                steps.push("Accounts");
            }
        }
        let own = page.map(|p| match p {
            "account" => self.account_name(),
            "statement" => "Add a statement".to_owned(),
            p if view == "overview" => label(&MY_PAGES, p).to_owned(),
            p => label(&PAGES, p).to_owned(),
        });
        let form = self.open_form().map(Form::title);
        let here = match (&self.detail, form) {
            (Some(key), _) => Some(self.known(key).map_or_else(|| key.clone(), |k| k.0)),
            (None, Some(form)) => Some(form.to_owned()),
            (None, None) => own.clone(),
        }?;
        let mut way = Breadcrumbs::new("fn-way");
        for step in steps {
            let go = on(cx, move |f, _, cx| {
                f.detail = None;
                match step {
                    "Finance" => f.set_view("overview", cx),
                    "Accounts" => f.open_page(Some("accounts"), cx),
                    _ => f.open_page(None, cx),
                }
            });
            way = way.step(step, go);
        }
        if self.detail.is_some() || form.is_some() {
            if let Some(own) = own.filter(|own| *own != here) {
                let up = on(cx, |f, window, cx| f.back(window, cx));
                way = way.step(own, up);
            }
        }
        Some(way.here(here))
    }

    fn head_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let mine = self.mine();
        let hide = if mine { "Hide amounts" } else { "Show amounts" };
        let turn = on(cx, move |f, _, cx| f.set_mine(!mine, cx));
        let eye = IconButton::new("fn-mine", hide, if mine { "eye" } else { "eye-closed" })
            .round()
            .on_click(move |_, window, cx| turn(window, cx));
        let more = menu::more("fn-more", self.more_entries(cx));
        let head = pane::page_head(&c).child(kit::icon("graph-line", tokens::ICON, c.fg_muted));
        let head = match self.way_el(cx) {
            Some(way) => head.child(div().min_w_0().child(way)),
            None => head.child("Finance"),
        };
        head.child(more).child(div().flex_1()).child(eye)
    }

    fn tabs_el(&self, cx: &mut Context<Self>) -> Div {
        let at = VIEWS.iter().position(|v| v.0 == self.view);
        let me = cx.weak_entity();
        let tabs = Choices::pills("fn-view", "Parts", VIEWS.map(|v| v.1), at).on_pick(move |i, _, cx| {
            let view = VIEWS[*i].0;
            let _ = me.update(cx, |f, cx| f.set_view(view, cx));
        });
        pane::bar_row().child(tabs)
    }

    fn body_el(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.detail.is_some() {
            return self.detail_el(cx).into_any_element();
        }
        if self.page == Some("statement") {
            return self.statement_el(cx).into_any_element();
        }
        if !self.mine() && matches!(self.view, "overview" | "portfolio") {
            return self.hidden_el(cx);
        }
        match self.view {
            "portfolio" => self.portfolio_el(cx).into_any_element(),
            "watchlist" => self.watchlist_el(cx),
            "overview" => self.mine_el(cx).into_any_element(),
            _ => self.markets_el(cx).into_any_element(),
        }
    }
}

impl Render for Finance {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let body = self.body_el(cx);
        let note = self.note.clone().map(|n| {
            let close = kit::icon_button("fn-note-close", "Close", "close", &c).on_click(cx.listener(|f, _, _, cx| {
                f.note = None;
                cx.notify();
            }));
            kit::note(n, c.fg_strong, vec![close], &c)
        });
        // The line over every page says it when the Mac does not answer.
        let stale = self.stale().filter(|_| !crate::shell::away::is(cx)).map(|e| {
            let retry = pane::button("fn-again", "Retry", cx, |f, _, cx| f.load(cx)).quiet();
            pane::failed(e, [retry], &c).into_any_element()
        });
        let stale = stale.or_else(|| self.sync_failure().map(|f| self.sync_failed_el(f, cx)));
        let tabs = (self.page.is_none() && self.detail.is_none()).then(|| self.tabs_el(cx));
        let head = self.head_el(cx);
        let column = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(COLUMN_W + tokens::SPACE_32 * 2.)
            .mx_auto()
            .px(tokens::SPACE_32)
            .pt(tokens::SPACE_32)
            .pb(tokens::SPACE_48)
            .child(body);
        let (id, scroll) = match &self.detail {
            Some(key) => {
                let known = self.stock.data.is_some() || self.instrument.data.is_some();
                ("finance-detail", self.detail_scroll.show(key, known))
            }
            None => ("finance-scroll", &self.scroll),
        };
        let page = pane::page().child(head).children(stale).children(tabs).child(
            div()
                .flex_1()
                .min_h_0()
                .child(kit::page(id, column).track_scroll(scroll)),
        );
        keys::over(div().id("finance"), CONTEXT, Some(scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::back_key))
            .size_full()
            .child(kit::noted(page, note))
    }
}
