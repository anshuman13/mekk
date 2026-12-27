// The Usage page of Settings: one account at a time with what is left of each limit, the peaks of the last 7 days and the
// tokens of each day (`usage_days.rs`).
use gpui_kit::prelude::*;
use gpui_kit::*;
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use tilework_gpui::{Button, Choices, Progress, Tone};

use super::data::{UsageAccount, UsageReport};
use super::usage::{self, LimitRow};
use crate::finance::view::nb;
use crate::hub::setup::ShowSettings;
use crate::net::Api;
use crate::page_text::PageText;
use crate::settings::parts;
use crate::shell::history::{Spot, Top};
use crate::theme::chart::{self, Series};
use crate::theme::{Colors, Theme, again, keys, kit, reason, tokens};
use crate::time::now_ms;

const METER_W: Pixels = px(96.);

pub struct UsagePage {
    api: Api,
    pub focus: FocusHandle,
    pub report: Option<UsageReport>,
    pub error: Option<String>,
    pub busy: bool,
    pub pick: String,
    // The tokens of 30 days and not of 7.
    pub month: bool,
    scroll: ScrollHandle,
    // The day the 7 days' chart points at.
    chart: Entity<chart::Cursor>,
}

impl EventEmitter<ShowSettings> for UsagePage {}

fn limits(a: &UsageAccount) -> Vec<LimitRow> {
    usage::limit_rows(a.latest.as_ref(), now_ms(), &TimeZone::system())
}

// The frame of a chart, with its name and what stands beside it.
fn chart_box(name: &'static str, end: Option<AnyElement>, chart: impl IntoElement, c: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_12)
        .p(tokens::SPACE_16)
        .rounded(tokens::R_CONTROL)
        .border_1()
        .border_color(c.border_strong)
        .child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_size(tokens::TEXT_BODY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.fg_strong)
                        .child(name),
                )
                .children(end.map(|e| div().flex_none().child(e))),
        )
        .child(chart)
}

impl UsagePage {
    pub fn new(api: Api, cx: &mut Context<Self>) -> Self {
        Self {
            api,
            focus: cx.focus_handle(),
            report: None,
            error: None,
            busy: false,
            pick: String::new(),
            month: false,
            scroll: ScrollHandle::new(),
            chart: chart::cursor(cx),
        }
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.notify();
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.usage() }).await;
            let _ = this.update(cx, |p, cx| {
                p.busy = false;
                match got {
                    Ok(r) => {
                        p.report = Some(r);
                        p.error = None;
                    }
                    Err(e) => p.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn account(&self) -> Option<&UsageAccount> {
        usage::account_of(&self.report.as_ref()?.accounts, &self.pick)
    }

    // Where it is scrolled to, for Back and Forward.
    pub fn place(&self) -> Spot {
        Spot::new(&[], Top::of(&self.scroll))
    }

    pub fn go_to(&mut self, spot: &Spot, _: &mut Window, cx: &mut Context<Self>) -> bool {
        spot.top.put(&self.scroll);
        cx.notify();
        true
    }

    // What a chat reads of it.
    pub fn page_text(&self) -> PageText {
        let page = PageText::new("Usage");
        let Some(a) = self.account() else { return page };
        let line = |r: LimitRow| format!("{}: {}% left. {}", r.label, r.left(), r.text);
        page.on(&a.name).list("Limits", limits(a).into_iter().map(line))
    }

    pub fn bridge_state(&self) -> Value {
        json!({
            "accounts": self.report.as_ref().map(|r| r.accounts.iter().map(|a| &a.account).collect::<Vec<_>>()),
            "account": self.account().map(|a| &a.account),
            "limits": self.account().map(|a| limits(a).into_iter().map(|r| r.label).collect::<Vec<_>>()),
            "month": self.month,
            "busy": self.busy,
            "error": self.error,
        })
    }

    fn picker(&self, cx: &mut Context<Self>) -> Option<Choices> {
        let accounts = &self.report.as_ref()?.accounts;
        if accounts.len() < 2 {
            return None;
        }
        let ids: Vec<String> = accounts.iter().map(|a| a.account.clone()).collect();
        let at = self
            .account()
            .and_then(|now| ids.iter().position(|id| *id == now.account));
        let names = accounts.iter().map(|a| a.name.clone());
        let pick = cx.listener(move |p, at: &usize, _, cx| {
            p.pick.clone_from(&ids[*at]);
            cx.notify();
        });
        Some(Choices::pills("usage-account", "Account", names, at).on_pick(pick))
    }

    // What is left of each limit, with a bar of what is used.
    fn limits_el(a: &UsageAccount, c: &Colors) -> Div {
        let rows = limits(a);
        if rows.is_empty() {
            return kit::empty("No limits sampled yet", c);
        }
        let rows = rows.into_iter().map(|r| {
            let name = SharedString::from(format!("usage-{}", r.label));
            let meter = Progress::new(name.clone(), r.label.clone()).done((r.pct / 100.0).min(1.0) as f32);
            let meter = if r.hot { meter.tone(Tone::Err) } else { meter };
            let id = SharedString::from(format!("{name}-row"));
            let left = format!("{}% left", r.left());
            let row = if r.hot {
                parts::row_wrong(id, r.label, r.text, c)
            } else {
                parts::row(id, r.label, r.text, c)
            };
            row.child(div().flex_none().w(METER_W).child(meter))
                .child(parts::value(left, c).min_w(px(64.)).text_right())
                .into_any_element()
        });
        parts::card(rows.collect(), c)
    }

    fn week_el(&self, a: &UsageAccount, c: &Colors) -> Option<Div> {
        let (five, week) = usage::day_peaks(&a.series, now_ms(), &TimeZone::system());
        if five.is_empty() && week.is_empty() {
            return None;
        }
        // The limits above say what is used now, these the highest of a day.
        let series = [("Highest 5 hours", c.chart1, five), ("Week", c.chart2, week)]
            .into_iter()
            .filter(|(_, _, points)| !points.is_empty())
            // An overrun limit is full, not outside the chart.
            .map(|(name, color, points)| Series::new(name, color, points.into_iter().map(|(d, v)| (d, v.min(100.0)))))
            .collect();
        let chart = chart::chart("usage-week", &self.chart, series, |n| format!("{}%", nb(n, 0, 0))).within(0.0, 100.0);
        Some(chart_box("Last 7 days", None, chart, c))
    }

    fn days_el(&self, a: &UsageAccount, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        if a.days.is_empty() {
            return None;
        }
        let n = if self.month { 30 } else { 7 };
        let days = &a.days[a.days.len().saturating_sub(n)..];
        let pick = cx.listener(|p, at: &usize, _, cx| {
            p.month = *at == 1;
            cx.notify();
        });
        let period = Choices::pills("usage-days", "Days", ["7 days", "30 days"], usize::from(self.month)).on_pick(pick);
        let chart = super::usage_days::days(days, c);
        Some(chart_box("Tokens each day", Some(period.into_any_element()), chart, c))
    }

    fn unread_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let why = reason(cx, self.error.clone()?);
        let retry = kit::button("usage-retry", "Retry", c).on_click(cx.listener(|p, _, _, cx| p.load(cx)));
        let row = parts::row("usage-unread", "Usage did not load", why, c).children(again(cx, retry));
        Some(parts::card(vec![row.into_any_element()], c))
    }
}

impl Render for UsagePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let a = self.account().cloned();
        let unread = self.unread_el(&c, cx);
        let waits = self.report.is_none() && unread.is_none();
        let page = parts::column()
            .child(parts::title("Usage", "What is left on each account", &c))
            .children(self.picker(cx).map(|p| div().flex().px(tokens::SPACE_16).child(p)))
            .children(unread)
            .when(waits, |d| d.child(kit::loading("usage-loading", 4)));
        let page = match &a {
            Some(a) => page
                .child(Self::limits_el(a, &c))
                .children(self.week_el(a, &c))
                .children(self.days_el(a, &c, cx)),
            None if self.report.is_some() => {
                let sign_in = Button::new("usage-sign-in", "Sign in")
                    .primary()
                    .round()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ShowSettings("Accounts"))));
                let row = parts::row("usage-none", "No account is signed in", "", &c).child(sign_in);
                page.child(parts::card(vec![row.into_any_element()], &c))
            }
            None => page,
        };
        keys::over(div().id("usage-page"), "Usage", Some(&self.scroll))
            .track_focus(&self.focus)
            .size_full()
            .child(kit::page("usage-scroll", page).track_scroll(&self.scroll))
    }
}
