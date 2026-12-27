// Settings > Models: what new sessions start with, and the OpenRouter models with their star, price and Use.
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Button, IconButton};

use super::data::{RouterModel, RouterView};
use super::{Settings, parts, router, rules};
use crate::theme::dialog::{self, Dialog};
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, kit, tokens};
use crate::time::clock;

// How many rows show at first, and with each press on more.
const ROWS: usize = 10;
const PRICE_W: Pixels = px(120.);

impl Settings {
    pub(super) fn models_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let about = "What a new session starts with. You can change it in the session.";
        let page = parts::column().child(parts::title("Models", about, c));
        let start = match &self.public {
            Some(_) => Some(self.start_row(c, cx)),
            None => None,
        };
        let page = match start {
            Some(Some(row)) => page
                .child(parts::head("New sessions", c))
                .child(parts::card(vec![row], c)),
            Some(None) => page,
            None if self.unread().is_some() => page,
            None => page.child(kit::loading("st-loading", 2)),
        };
        let refresh = IconButton::new("st-refresh", "Read the models again", "refresh")
            .disabled(self.busy)
            .on_click(cx.listener(|s, _, window, cx| s.router_load(None, true, window, cx)));
        let head = parts::head("OpenRouter models", c);
        match &self.router {
            None => page.child(head).child(kit::loading("st-models", 4)),
            Some(v) if !v.has_key => {
                let add = Button::new("st-key-add", "Add key")
                    .round()
                    .on_click(cx.listener(|s, _, window, cx| s.go("Accounts", window, cx)));
                let row = parts::row("st-no-key", "No key yet", "OpenRouter needs a key first", c).child(add);
                page.child(head).child(parts::card(vec![row.into_any_element()], c))
            }
            Some(v) if v.catalog.stale => page.child(head).child(self.no_answer(v, c, cx)),
            Some(v) => {
                let about = div()
                    .px(tokens::SPACE_16)
                    .mt(-tokens::SPACE_12)
                    .text_color(c.fg_muted)
                    .child("Dollars for a million tokens, in / out.");
                page.child(head.child(refresh))
                    .child(about)
                    .child(self.models_find(c, cx))
                    .child(self.models_list(v, c, cx))
            }
        }
    }

    fn start_row(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let public = self.public.as_ref()?;
        let now = rules::current_provider(&public.providers, public.default_provider.as_deref())?;
        let enabled = public.providers.iter().filter(|p| p.enabled);
        let entries = enabled.map(|p| {
            let (me, id) = (cx.entity().downgrade(), p.id.clone());
            Entry::toggle(p.label.clone(), p.id == now.id, move |window, cx| {
                let _ = me.update(cx, |s, cx| s.pick_provider(id.clone(), window, cx));
            })
        });
        let pick = menu::choose("st-provider", entries.collect());
        Some(
            parts::row("st-start", "Start with", "", c)
                .child(pick)
                .into_any_element(),
        )
    }

    // The server takes no model from a list it could not refresh.
    fn no_answer(&self, v: &RouterView, c: &Colors, cx: &mut Context<Self>) -> Div {
        let old = v.catalog.fetched_at.map_or("No model can be picked now".into(), |at| {
            format!("The list from {} cannot be used to pick a model", clock(at))
        });
        let retry = Button::new("st-router-retry", "Retry")
            .round()
            .disabled(self.busy)
            .on_click(cx.listener(|s, _, window, cx| s.router_load(None, true, window, cx)));
        let row = parts::row("st-router-away", "OpenRouter does not answer", old, c).child(retry);
        parts::card(vec![row.into_any_element()], c)
    }

    fn models_find(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let clear = (!self.model.read(cx).value().is_empty()).then(|| {
            kit::icon_button("st-model-clear", "Clear", "close", c).on_click(cx.listener(|s, _, window, cx| {
                s.model.update(cx, |i, cx| i.set_value("", window, cx));
            }))
        });
        parts::filter(&self.model, c).children(clear)
    }

    fn models_list(&self, v: &RouterView, c: &Colors, cx: &mut Context<Self>) -> Div {
        let query = self.model_query(cx);
        let models = router::listed(v, &query);
        if models.is_empty() {
            return parts::footnote(format!("No model fits \u{201c}{query}\u{201d}"), c);
        }
        let used = v.selection.as_ref().map(|s| s.id.as_str());
        let n = models.len();
        let shown = models.into_iter().take(self.models_shown.max(ROWS));
        let mut rows: Vec<_> = shown.map(|m| self.model_row(m, v, used, c, cx)).collect();
        let left = n - rows.len();
        if left > 0 {
            let more = kit::more_row("st-models-more", format!("Show {} more", left.min(ROWS * 2)), c).on_click(
                cx.listener(|s, _, _, cx| {
                    s.models_shown = s.models_shown.max(ROWS) + ROWS * 2;
                    cx.notify();
                }),
            );
            rows.push(more.into_any_element());
        }
        parts::card(rows, c)
    }

    fn model_row(
        &self,
        m: RouterModel,
        v: &RouterView,
        used: Option<&str>,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = v.favorites.contains(&m.id);
        let key = |part: &str| SharedString::from(format!("st-{part}-{}", m.id));
        let id = m.id.clone();
        let (label, icon) = if on {
            ("Remove star", "star-full")
        } else {
            ("Star", "star")
        };
        let star = IconButton::new(key("star"), label, icon)
            .disabled(self.busy)
            .on_click(cx.listener(move |s, _, window, cx| s.star(id.clone(), window, cx)));
        let says = [
            Some(m.id.clone()),
            m.context.map(|n| format!("{n} tokens at most")),
            Some(if m.tools { "Tools" } else { "No tools" }.into()),
        ];
        let says = says.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
        let end = if used == Some(m.id.as_str()) {
            kit::icon("check", tokens::ICON, c.fg_strong).into_any_element()
        } else {
            let model = m.clone();
            let press = cx.listener(move |s, _, window, cx| s.ask_model(model.clone(), window, cx));
            Button::new(key("use"), "Use")
                .quiet()
                .round()
                .disabled(self.busy)
                .on_click(press)
                .into_any_element()
        };
        let words = parts::row(key("model"), router::model_name(&m.id), router::maker_name(&m.id), c);
        let price = parts::quiet_value(router::short_price(&m), c).w(PRICE_W).text_right();
        let price = price.id(key("price")).tip(says);
        // The star stands before the name, at the inset of the other rows.
        div()
            .flex()
            .items_center()
            .pl(tokens::SPACE_8)
            .child(star)
            .child(
                words
                    .flex_1()
                    .pl(tokens::SPACE_8)
                    .child(price)
                    .child(div().flex().flex_none().w(px(60.)).justify_end().child(end)),
            )
            .into_any_element()
    }

    fn star(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(v) = &self.router else { return };
        let mut stars = v.favorites.clone();
        if stars.contains(&id) {
            stars.retain(|s| *s != id);
        } else {
            stars.push(id);
        }
        self.router_load(Some(json!({ "favorites": stars })), false, window, cx);
    }

    // One that costs money, or whose price is not known, asks first.
    fn ask_model(&mut self, m: RouterModel, window: &mut Window, cx: &mut Context<Self>) {
        if router::asks_first(&m) {
            self.model_asks = Some(m);
            cx.notify();
        } else {
            self.use_model(&m, window, cx);
        }
    }

    fn use_model(&mut self, m: &RouterModel, window: &mut Window, cx: &mut Context<Self>) {
        self.model_asks = None;
        let choice = json!({ "selection": { "id": m.id, "billing": router::consent(m) } });
        self.router_load(Some(choice), false, window, cx);
        cx.notify();
    }

    pub(super) fn models_asks(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let m = self.model_asks.clone()?;
        let title = format!("Use {} for new sessions?", router::model_name(&m.id));
        let text = router::costs_text(&m);
        let yes = cx.listener(move |s, _, window, cx| s.use_model(&m, window, cx));
        let no = cx.listener(|s, _, _, cx| {
            s.model_asks = None;
            cx.notify();
        });
        Some(dialog::dialog("model-use", title, text, "Use it", yes, no))
    }
}
