// The search field of the Watchlist. Typing narrows the list to what it finds there; Enter looks the words up at Interactive
// Brokers, which can take 2 minutes and goes on while another page shows. A click on what IB found adds it.
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::finance::Finance;
use crate::finance::data::{Hit, WatchEntry};
use crate::finance::market::WatchRow;
use crate::finance::view::{line, link, muted, named, part, rows, said, section};
use crate::pane;
use crate::theme::{Theme, kit, tokens};

enum Answer {
    // IB was not asked for the typed words.
    Unasked,
    Waits,
    Failed(String),
    Hits(Vec<Hit>),
}

pub(crate) struct Find {
    pub(crate) text: Entity<InputState>,
    // The words IB was asked for, and what came of it.
    asked: String,
    answer: Answer,
    // Dropped when the search is given up, so that a late answer goes nowhere.
    _run: Option<Task<()>>,
    // The symbol that is being added.
    adding: Option<String>,
    _sub: Subscription,
}

impl Find {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Finance>) -> Self {
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Find or add a stock..."));
        let sub = cx.subscribe(&text, |f, _, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { .. } => f.search_ib(cx),
            InputEvent::Change => {
                // Another question.
                if f.find.words(cx) != f.find.asked {
                    f.find.forget();
                }
                cx.notify();
            }
            _ => {}
        });
        Self {
            text,
            asked: String::new(),
            answer: Answer::Unasked,
            _run: None,
            adding: None,
            _sub: sub,
        }
    }

    pub(super) fn words(&self, cx: &App) -> String {
        self.text.read(cx).value().trim().to_string()
    }

    fn forget(&mut self) {
        self.asked.clear();
        self.answer = Answer::Unasked;
        self._run = None;
    }

    pub(crate) fn hits(&self) -> Option<usize> {
        match &self.answer {
            Answer::Hits(hits) => Some(hits.len()),
            _ => None,
        }
    }
}

// Whether a row of the list has every word in its name or symbol.
pub(super) fn has_words(r: &WatchRow, words: &str) -> bool {
    let text = format!("{} {}", r.symbol, r.name).to_lowercase();
    words.to_lowercase().split_whitespace().all(|w| text.contains(w))
}

// "AMD, NASDAQ", with the kind of what is no share or fund.
fn details(h: &Hit) -> String {
    let kind = if h.sec_type == "STK" { "" } else { h.sec_type.as_str() };
    let parts = [h.symbol.as_str(), h.exchange.as_str(), kind];
    let known: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    known.join(", ")
}

impl Finance {
    fn search_ib(&mut self, cx: &mut Context<Self>) {
        let words = self.find.words(cx);
        let waits = matches!(self.find.answer, Answer::Waits);
        if words.is_empty() || (waits && words == self.find.asked) {
            return;
        }
        self.find.asked.clone_from(&words);
        self.find.answer = Answer::Waits;
        let api = self.api.clone();
        self.find._run = Some(cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.finance_search::<Vec<Hit>>(&words) })
                .await;
            let _ = this.update(cx, |f, cx| {
                f.find.answer = match got {
                    Ok(hits) => Answer::Hits(hits),
                    Err(e) => Answer::Failed(e),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    // Empties the field, and gives up a search that runs; false when there was nothing to clear.
    pub(crate) fn clear_find(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.find.text.read(cx).value().is_empty() {
            return false;
        }
        self.find.forget();
        self.find.text.update(cx, |i, cx| i.set_value("", window, cx));
        cx.notify();
        true
    }

    fn watch(&mut self, hit: Hit, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.adding.is_some() {
            return;
        }
        self.find.adding = Some(hit.symbol.clone());
        cx.notify();
        let api = self.api.clone();
        cx.spawn_in(window, async move |this, cx| {
            let sent = hit.clone();
            let got = cx
                .background_spawn(async move { api.finance_watch(&serde_json::json!(sent)) })
                .await;
            let _ = this.update_in(cx, |f, window, cx| f.watched(&hit, got, window, cx));
        })
        .detach();
    }

    // The server answered whether the symbol is new on the list.
    fn watched(&mut self, hit: &Hit, got: Result<bool, String>, window: &mut Window, cx: &mut Context<Self>) {
        self.find.adding = None;
        let symbol = &hit.symbol;
        match got {
            Ok(new) => {
                self.say(
                    if new {
                        format!("Added {symbol}, its prices are loading")
                    } else {
                        format!("{symbol} is already on the watchlist")
                    },
                    cx,
                );
                if let Some(m) = self.market.data.as_mut().filter(|_| new) {
                    m.watchlist.push(WatchEntry {
                        symbol: symbol.clone(),
                        name: hit.name.clone(),
                        conid: Some(hit.conid),
                        exchange: hit.exchange.clone(),
                        sec_type: hit.sec_type.clone(),
                        source: "user".into(),
                        ..Default::default()
                    });
                }
                // The row that had the focus goes.
                if self.focus.contains_focused(window, cx) {
                    self.focus.focus(window, cx);
                }
                self.clear_find(window, cx);
                self.load_market(cx);
            }
            Err(e) => self.say(format!("Could not add {symbol}: {e}"), cx),
        }
    }

    // The field, and under it what Interactive Brokers says about the words in it.
    pub(super) fn find_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let words = self.find.words(cx);
        let under = match &self.find.answer {
            Answer::Unasked if words.is_empty() => None,
            Answer::Unasked => {
                let row = line("fn-find-ask")
                    .child(named(format!("Look for “{words}” on Interactive Brokers"), None, &c))
                    .child(muted("Enter", &c));
                let row = link(row, &c, cx).on_click(cx.listener(|f, _, _, cx| f.search_ib(cx)));
                Some(rows([row.into_any_element()], &c))
            }
            Answer::Waits => {
                let stop = pane::button("fn-find-stop", "Cancel", cx, |f, _, cx| {
                    f.find.forget();
                    cx.notify();
                });
                let text = "Looking on Interactive Brokers. Up to 2 minutes, and you can leave";
                Some(said(text, Some(stop.quiet()), &c))
            }
            Answer::Failed(e) => {
                let retry = pane::button("fn-find-retry", "Retry", cx, |f, _, cx| f.search_ib(cx));
                Some(said(
                    format!("Could not look on Interactive Brokers: {e}"),
                    Some(retry.quiet()),
                    &c,
                ))
            }
            Answer::Hits(hits) if hits.is_empty() => {
                Some(said(format!("Interactive Brokers has nothing for “{words}”"), None, &c))
            }
            Answer::Hits(hits) => {
                let list: Vec<AnyElement> = hits.iter().enumerate().map(|(i, h)| self.hit_row(i, h, cx)).collect();
                Some(part(section("On Interactive Brokers", None, &c), rows(list, &c)))
            }
        };
        let field = div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_4)
            .child(kit::icon("search", tokens::ICON, c.fg_muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.find.text).appearance(false)),
            );
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(field)
            .children(under)
    }

    // A click adds it, or opens it when it is on the list already.
    fn hit_row(&self, i: usize, h: &Hit, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let end = if self.is_watched(&h.symbol) {
            "On the watchlist"
        } else if self.find.adding.as_ref() == Some(&h.symbol) {
            "Adding"
        } else {
            "Add"
        };
        let name = if h.name.is_empty() { &h.symbol } else { &h.name };
        let row = line(("fn-hit", i))
            .child(named(name.clone(), Some(details(h)), &c))
            .child(muted(end, &c));
        let hit = h.clone();
        link(row, &c, cx)
            .on_click(cx.listener(move |f, _, window, cx| {
                if f.is_watched(&hit.symbol) {
                    f.open(hit.symbol.clone(), window, cx);
                } else {
                    f.watch(hit.clone(), window, cx);
                }
            }))
            .into_any_element()
    }
}
