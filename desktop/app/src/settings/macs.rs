// Settings > Macs: every Mac this one has used, the update of the app, and what runs on the Mac in use.
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::Value;
use tilework_gpui::Button;

use super::rules::{self, MacButton, MacRow};
use super::{Settings, parts};
use crate::hub::Hub;
use crate::shell::update::AppUpdate;
use crate::theme::dialog::{self, Dialog};
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, kit, tokens};
use crate::time::{now_ms, stamp};

// What Mordin reads, by the name its scans begin with.
const READS: [(&str, &str); 3] = [("Calendar", "calendar"), ("Mail", "gmail"), ("Slack", "slack")];
const MINUTE: i64 = 60_000;

// "2 min ago", or when it was once that is an hour ago, as `readAgo` on the phone.
fn read_ago(at: i64, now: i64) -> String {
    match (now - at) / MINUTE {
        ..1 => "just now".into(),
        n @ 1..60 => format!("{n} min ago"),
        _ => format!("at {}", stamp(at, now)),
    }
}

// When one of them was last read and whether a read failed since. None when it is not connected.
fn read_line(scans: &[Value], name: &str, now: i64) -> Option<(String, bool)> {
    let of = scans
        .iter()
        .filter(|s| s["scan"].as_str().is_some_and(|n| n.starts_with(name)));
    let read: Vec<_> = of.filter(|s| s["missing"] != true && !s["ok"].is_null()).collect();
    let last = read.iter().filter_map(|s| s["ok"].as_i64()).min()?;
    // It failed or hangs since the last good read, as `SyncScan.bad` on the phone.
    let at = |s: &Value, key: &str| s[key].as_i64().unwrap_or(0);
    let fails = |s: &Value| !s["error"].is_null() && at(s, "failed") >= at(s, "ok") || at(s, "stalled") > at(s, "ok");
    let bad = read.iter().any(|s| fails(s));
    let line = if bad {
        format!("Not read since {}", stamp(last, now))
    } else {
        format!("Read {}", read_ago(last, now))
    };
    Some((line, bad))
}

impl Settings {
    // Mordin and the update of the app, which the shell makes after this page.
    pub fn show_with(&mut self, hub: Entity<Hub>, update: Entity<AppUpdate>, cx: &mut Context<Self>) {
        cx.observe(&update, |_, _, cx| cx.notify()).detach();
        cx.observe(&hub, |s, _, cx| {
            if s.group == "Macs" {
                cx.notify();
            }
        })
        .detach();
        self.beside = Some((hub, update));
    }

    pub(super) fn macs_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let rows = self.mac_rows(cx).into_iter().map(|r| Self::mac_row(r, c, cx)).collect();
        let problem = self.connect.as_ref().and_then(|x| x.netbird.clone());
        let page = parts::column()
            .child(parts::title(
                "Macs",
                "Where Mekk runs. This window shows one of them.",
                c,
            ))
            .child(parts::card(rows, c))
            .children(problem.map(|t| parts::footnote(t, c)));
        let Some((hub, update)) = self.beside.clone() else {
            return page;
        };
        page.child(parts::head("Update", c))
            .child(parts::card(vec![Self::update_row(&update, c, cx)], c))
            .child(parts::head(format!("On {}", self.mac_name(cx)), c))
            .child(parts::card(self.runs(&hub, c, cx), c))
    }

    fn mac_row(row: MacRow, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let MacRow { name, url, under, .. } = row;
        let button = row.button.map(|b| {
            let to = url.clone();
            let id = SharedString::from(format!("st-mac-{url}"));
            let press = cx.listener(move |s, _: &ClickEvent, window, cx| match b {
                MacButton::Use => s.use_mac(&to, window, cx),
                MacButton::Retry => s.retry_mac(to.clone(), cx),
            });
            match b {
                MacButton::Use => Button::new(id, "Use").round(),
                MacButton::Retry => Button::new(id, "Retry").quiet().round(),
            }
            .on_click(press)
        });
        let copied = url.clone();
        let mut entries = vec![Entry::new("Copy address", "copy", move |_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
        })];
        // This computer is always there to come back to.
        if !row.on && !rules::is_local(&url) {
            let (me, gone) = (cx.entity().downgrade(), url.clone());
            entries.push(Entry::new("Remove from the list", "trash", move |_, cx| {
                let _ = me.update(cx, |s, cx| {
                    s.mac_asks = Some(gone.clone());
                    cx.notify();
                });
            }));
        }
        let id = SharedString::from(format!("st-mac-row-{url}"));
        let away = row.on && row.button.is_some();
        let words = if away {
            parts::row_wrong(id, name, under, c)
        } else {
            parts::row(id, name, under, c)
        };
        div()
            .flex()
            .items_center()
            .pl(tokens::SPACE_16)
            .child(kit::tile("vm", c.fg_muted))
            .child(
                words
                    .flex_1()
                    .children(button)
                    .child(menu::more(SharedString::from(format!("st-mac-more-{url}")), entries))
                    .tip(url),
            )
            .into_any_element()
    }

    fn update_row(update: &Entity<AppUpdate>, c: &Colors, cx: &App) -> AnyElement {
        let u = update.read(cx);
        let version = option_env!("AGENTVIEW_VERSION").unwrap_or("Development build");
        let press = |label: &'static str| {
            let update = update.clone();
            Button::new("st-update", label)
                .round()
                .on_click(move |_, _, cx| update.update(cx, |u, cx| u.click(cx)))
        };
        let row = |name: &'static str, under: String| parts::row("st-update-row", name, under, c);
        let row = match u.item() {
            _ if u.failed => row("The update failed", "The version you have still runs.".into()).child(press("Retry")),
            None => row("Mekk is up to date", format!("Version {version}")),
            Some(item) if !item.click => row(
                "Building the update",
                format!("Version {version} runs until it is done"),
            ),
            Some(item) if item.restarts() => {
                let under = "Mekk opens again on this page. Your sessions work on.";
                row("A new version is ready", under.into()).child(press("Restart").primary())
            }
            Some(_) => {
                row("There is a new version", format!("You have version {version}")).child(press("Update").primary())
            }
        };
        row.into_any_element()
    }

    fn runs(&self, hub: &Entity<Hub>, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let now = now_ms();
        let (answers, scans) = (hub.read(cx).unsynced.is_none(), hub.read(cx).scans.clone());
        let mordin = if answers {
            parts::row("st-mordin", "Mordin", "Answers", c).child(kit::icon("check", tokens::ICON, c.ok))
        } else {
            parts::row_wrong("st-mordin", "Mordin", "Does not answer", c)
        };
        let mut rows = vec![mordin.into_any_element()];
        for (name, scan) in READS {
            let Some((line, bad)) = read_line(&scans, scan, now) else {
                continue;
            };
            let id = SharedString::from(format!("st-read-{scan}"));
            if !bad {
                rows.push(parts::row(id, name, line, c).into_any_element());
                continue;
            }
            let broken = format!("scan:{scan}");
            let fix = self
                .setup
                .read(cx)
                .rows()
                .iter()
                .find(|r| r.id.starts_with(&broken))
                .cloned();
            let act = fix.map(|r| self.setup.update(cx, |s, cx| s.act_quiet(&r, c, cx)));
            rows.push(parts::row_wrong(id, name, line, c).children(act).into_any_element());
        }
        rows
    }

    pub(super) fn macs_asks(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let url = self.mac_asks.clone()?;
        let yes = cx.listener(move |s, _, _, cx| {
            s.mac_asks = None;
            s.remove_mac(&url, cx);
        });
        let no = cx.listener(|s, _, _, cx| {
            s.mac_asks = None;
            cx.notify();
        });
        let text = "Mekk on it goes on, and it comes back when it is found again.";
        Some(dialog::dialog("mac-remove", "Remove this Mac from the list?", text, "Remove", yes, no).deletes())
    }
}
