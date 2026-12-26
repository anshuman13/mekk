// What is wrong when a Mac does not answer: since when, the way on, and what to check. Mordin's Mac has no other to use,
// because every Mac reaches the same Mordin.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::{Away, now, words};
use crate::page_text::PageText;
use crate::settings::prefs::Prefs;
use crate::shell::Shell;
use crate::theme::{Theme, keys, kit, tokens};
use crate::time::now_ms;

const CONTEXT: &str = "Away";

struct Wrong {
    mac: String,
    seen: Option<i64>,
    url: Option<String>,
    mordins: bool,
}

impl Shell {
    fn wrong(&self, cx: &App) -> Option<Wrong> {
        match now(cx) {
            Away::No => None,
            Away::Mac(mac) => Some(Wrong {
                mac,
                seen: self.seen_at(cx),
                url: Some(self.store.read(cx).api().base().to_owned()),
                mordins: false,
            }),
            Away::Mordin(mac) => Some(Wrong {
                seen: self.hub.read(cx).synced_at,
                url: Prefs::of(cx).macs.iter().find(|m| m.name == mac).map(|m| m.url.clone()),
                mac,
                mordins: true,
            }),
        }
    }

    pub(in crate::shell) fn away_text(&self, cx: &App) -> PageText {
        let page = PageText::new("What is wrong");
        let Some(w) = self.wrong(cx) else {
            return page;
        };
        page.line(words::away_line(&w.mac, w.seen, now_ms()))
    }

    pub(in crate::shell) fn away_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let Some(Wrong {
            mac,
            seen,
            url,
            mordins,
        }) = self.wrong(cx)
        else {
            return div().into_any_element();
        };
        let other = if mordins {
            Err(false)
        } else {
            self.settings.read(cx).other_mac(cx)
        };
        let alone = other == Err(false);
        let retry = Button::new("away-page-retry", "Retry").on_click(cx.listener(|s, _, _, cx| {
            s.look_again(cx);
            s.settings.update(cx, |p, cx| p.look_for_macs(true, cx));
        }));
        let switch = other.ok().map(|m| {
            Button::new("away-use", format!("Use {}", m.name))
                .primary()
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.settings.update(cx, |p, cx| p.use_mac(&m.url, window, cx));
                }))
        });
        let ways = div()
            .flex()
            .flex_wrap()
            .gap(tokens::SPACE_8)
            .children(switch)
            .child(if alone { retry.primary() } else { retry });
        let row = |id: &'static str, text: String| kit::still_row(id).child(kit::lines(text, None, &c));
        let mut checks = vec![
            row("away-awake", format!("Check that {mac} is awake")).into_any_element(),
            row("away-netbird", "Check that both are in NetBird".into()).into_any_element(),
        ];
        checks.extend(url.map(|url| {
            let address = url.split("://").nth(1).unwrap_or(&url).to_owned();
            row("away-address", "Address".into())
                .child(kit::end(address, c.fg_muted))
                .into_any_element()
        }));
        let title = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_4)
            .child(kit::item_title(format!("{mac} does not answer"), &c))
            .children(words::since_line(seen, now_ms()).map(|s| div().text_color(c.fg_muted).child(s)));
        let list = kit::list(checks, kit::ROW_PAD, &c);
        let column = kit::column()
            .child(title)
            .child(ways)
            .child(kit::group(kit::section("If it stays like this", &c), list));
        keys::over(div().id("away-over"), CONTEXT, None)
            .debug_selector(|| "away-page".into())
            .track_focus(&self.away_focus)
            .size_full()
            .child(kit::page("away-page", column))
            .into_any_element()
    }
}
