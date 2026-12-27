// Settings > Notifications. What shows on this computer is asked of its own server, as its notifications come from
// there. The hours of the night hold on every device and go to the Mac in use, which tells the others.
use std::time::Duration;

use gpui_kit::*;
use serde_json::{Value, json};

use super::data::{NoticeKinds, NoticePage, Quiet};
use super::parts::{self, footnote};
use super::{Settings, not_saved};
use crate::net::{Api, local};
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, kit};

// How often the page is read again while a device still has the old hours.
const LOOK_AGAIN: Duration = Duration::from_secs(4);

type FlipKind = fn(&mut NoticeKinds, bool);
type FlipQuiet = fn(&mut Quiet, bool);

// A value as it shows, and as its server last said it: what shows goes back when a change could not be saved.
#[derive(Default)]
struct Shown<T> {
    now: Option<T>,
    said: Option<T>,
    unread: Option<String>,
    // Counts the changes, so an answer from before the newest one is dropped.
    change: usize,
}

impl<T: Clone> Shown<T> {
    fn read(&mut self, got: Result<T, String>, change: usize) {
        if change != self.change {
            return;
        }
        match got {
            Ok(v) => {
                self.said = Some(v.clone());
                self.now = Some(v);
                self.unread = None;
            }
            Err(e) => self.unread = Some(e),
        }
    }

    fn set(&mut self, v: T) -> usize {
        self.now = Some(v);
        self.change += 1;
        self.change
    }

    // The reason it was not saved, for the note.
    fn saved(&mut self, got: Result<T, String>, change: usize) -> Option<String> {
        match got {
            Ok(v) => {
                self.said = Some(v.clone());
                if change == self.change {
                    self.now = Some(v);
                }
                None
            }
            Err(e) => {
                if change == self.change {
                    self.now = self.said.clone();
                }
                Some(not_saved(e))
            }
        }
    }
}

#[derive(Default)]
pub struct Notices {
    kinds: Shown<NoticeKinds>,
    quiet: Shown<Quiet>,
    waits: String,
    again: Option<Task<()>>,
}

impl Notices {
    pub fn unread(&self) -> Option<&String> {
        self.quiet.unread.as_ref().or(self.kinds.unread.as_ref())
    }

    pub fn facts(&self) -> Value {
        json!({ "kinds": self.kinds.now, "quiet": self.quiet.now, "waits": self.waits })
    }
}

pub(super) fn hour(h: u32) -> String {
    format!("{h:02}:00")
}

impl Settings {
    pub(super) fn load_notices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (kinds, quiet) = (self.notices.kinds.change, self.notices.quiet.change);
        self.fetch(
            |api| {
                let page = api.notices();
                let here = if api.base() == local() {
                    page.clone()
                } else {
                    Api::new(local()).notices()
                };
                Ok((page, here))
            },
            move |s, (page, here), _, _| {
                let n = &mut s.notices;
                n.kinds.read(here.map(|p| p.kinds), kinds);
                if quiet == n.quiet.change
                    && let Ok(p) = &page
                {
                    n.waits = p.waits.clone();
                }
                n.quiet.read(page.map(|p| p.quiet), quiet);
            },
            window,
            cx,
        );
    }

    fn set_kind(&mut self, flip: FlipKind, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut kinds) = self.notices.kinds.now.clone() else {
            return;
        };
        flip(&mut kinds, on);
        self.note = None;
        let change = self.notices.kinds.set(kinds.clone());
        self.fetch(
            move |_| Ok(Api::new(local()).save_notice_kinds(&kinds)),
            move |s, got, _, _| {
                let why = s.notices.kinds.saved(got.map(|p| p.kinds), change);
                if let Some(e) = why {
                    s.failed(e);
                }
            },
            window,
            cx,
        );
        cx.notify();
    }

    fn set_quiet(&mut self, edit: impl FnOnce(&mut Quiet), window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut quiet) = self.notices.quiet.now.clone() else {
            return;
        };
        edit(&mut quiet);
        self.note = None;
        let change = self.notices.quiet.set(quiet.clone());
        self.fetch(
            move |api| Ok(api.save_quiet(&quiet)),
            move |s, got, _, _| {
                let n = &mut s.notices;
                if change == n.quiet.change
                    && let Ok(NoticePage { waits, .. }) = &got
                {
                    n.waits = waits.clone();
                }
                if let Some(e) = n.quiet.saved(got.map(|p| p.quiet), change) {
                    s.failed(e);
                }
            },
            window,
            cx,
        );
        cx.notify();
    }

    // Starts from what is drawn, so it ends when the page is left.
    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notices.waits.is_empty() || self.notices.again.is_some() {
            return;
        }
        self.notices.again = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(LOOK_AGAIN).await;
            let _ = this.update_in(cx, |s, window, cx| {
                s.notices.again = None;
                s.load_notices(window, cx);
            });
        }));
    }

    fn hour_choice(&self, id: &'static str, q: &Quiet, from: bool, cx: &mut Context<Self>) -> AnyElement {
        let (chosen, other) = if from { (q.from, q.to) } else { (q.to, q.from) };
        let entries: Vec<_> = (0..24)
            .map(|h| {
                let me = cx.entity().downgrade();
                Entry::toggle(hour(h), h == chosen, move |window, cx| {
                    let set = |q: &mut Quiet| if from { q.from = h } else { q.to = h };
                    let _ = me.update(cx, |s, cx| s.set_quiet(set, window, cx));
                })
                .disabled(h == other)
            })
            .collect();
        menu::choose(id, entries).into_any_element()
    }

    pub(super) fn notices_el(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.look_again(window, cx);
        let c = Theme::of(cx).c;
        let kinds = self.notices.kinds.now.clone().map(|k| self.kind_rows(&k, &c, cx));
        let night = self.notices.quiet.now.clone().map(|q| self.night_rows(&q, &c, cx));
        let loads = (kinds.is_none() || night.is_none()) && self.notices.unread().is_none();
        let waits = self.notices.waits.clone();
        let mut page = parts::column().child(parts::title("Notifications", "What makes a sound on this Mac", &c));
        for (name, rows) in [("On this Mac", kinds), ("Night", night)] {
            if let Some(rows) = rows {
                page = page.child(parts::head(name, &c)).child(parts::card(rows, &c));
            }
        }
        page.children((!waits.is_empty()).then(|| footnote(waits, &c)))
            .children(loads.then(|| kit::loading("st-notices-loading", 3)))
    }

    fn kind_rows(&self, k: &NoticeKinds, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let kinds: [(&str, &'static str, &'static str, bool, FlipKind); 3] = [
            (
                "needs",
                "Needs you",
                "A question, a plan or a request",
                k.needs,
                |k, on| k.needs = on,
            ),
            (
                "finished",
                "Finished",
                "A session or a build is done",
                k.finished,
                |k, on| k.finished = on,
            ),
            ("failed", "Failed", "Something stopped by itself", k.failed, |k, on| {
                k.failed = on
            }),
        ];
        let rows = kinds.map(|(id, label, hint, on, flip)| {
            let switch = kit::toggle(SharedString::from(format!("st-notice-{id}")), label, on, c)
                .on_click(cx.listener(move |s, _, window, cx| s.set_kind(flip, !on, window, cx)));
            parts::row(SharedString::from(format!("st-{id}")), label, hint, c)
                .child(switch)
                .into_any_element()
        });
        rows.into()
    }

    fn night_rows(&self, q: &Quiet, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let switch = |id: &'static str, label: &'static str, on: bool, flip: FlipQuiet, cx: &mut Context<Self>| {
            kit::toggle(id, label, on, c)
                .on_click(cx.listener(move |s, _, window, cx| s.set_quiet(|q| flip(q, !on), window, cx)))
        };
        let nights = switch("st-quiet", "Quiet nights", q.on, |q, on| q.on = on, cx);
        let row = |id: &'static str, name: &'static str, under: &'static str| parts::row(id, name, under, c);
        let mut rows = vec![row("st-nights", "Quiet nights", "On your phone and your Macs").child(nights)];
        if q.on {
            let ring = "Ring when a session needs you or fails";
            let rings = switch("st-quiet-ring", ring, q.ring, |q, on| q.ring = on, cx);
            rows.extend([
                row("st-quiet-from", "From", "").child(self.hour_choice("st-from", q, true, cx)),
                row("st-quiet-to", "To", "One message then says what waits for you")
                    .child(self.hour_choice("st-to", q, false, cx)),
                row("st-quiet-rings", ring, "").child(rings),
            ]);
        }
        rows.into_iter().map(IntoElement::into_any_element).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Shown;

    #[test]
    fn a_change_that_was_not_saved_goes_back_to_what_the_server_has() {
        let mut s = Shown::default();
        s.read(Ok(22), 0);
        let first = s.set(23);
        // The page was read before the change.
        s.read(Ok(22), 0);
        assert_eq!(s.now, Some(23));
        let second = s.set(21);
        assert_eq!(s.saved(Ok(23), first), None);
        assert_eq!(s.now, Some(21));
        assert_eq!(s.saved(Err("away".into()), second), Some("Not saved: away".into()));
        assert_eq!(s.now, Some(23));
    }
}
