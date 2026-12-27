// What was in the way a moment ago and is over, so Home says once that it is back.
use super::Home;
use crate::time::now_ms;
use gpui_kit::Context;

// How long it is said.
const BACK_FOR: i64 = 10 * 60_000;
pub const CALENDAR: &str = "scan:calendar:";

#[derive(Default)]
pub struct Trouble {
    // The number of accounts that were full.
    full: Option<usize>,
    calendar: bool,
    back: Option<(String, i64)>,
}

impl Trouble {
    pub fn back(&self, now: i64) -> Option<&str> {
        let fresh = self.back.as_ref().filter(|b| now - b.1 < BACK_FOR);
        fresh.map(|b| b.0.as_str())
    }

    fn see(&mut self, (offline, full, calendar): (bool, Option<usize>, bool), now: i64) {
        // Without a connection the rest is not known.
        if offline {
            return;
        }
        let said = if self.calendar && !calendar {
            Some("The calendar is back. Nothing was missed.".into())
        } else if self.full.is_some() && full.is_none() {
            let who = if self.full == Some(1) {
                "Your account is free again."
            } else {
                "The accounts are free again."
            };
            Some(format!("{who} What waited runs now."))
        } else {
            None
        };
        if let Some(said) = said {
            self.back = Some((said, now));
        }
        (self.full, self.calendar) = (full, calendar);
    }
}

impl Home {
    pub fn mac(&self) -> &str {
        if self.kept.mac.is_empty() {
            "Mordin's Mac"
        } else {
            &self.kept.mac
        }
    }

    // Follows what is in the way, and learns the name of Mordin's Mac once it answers.
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        let (hub, now) = (self.hub.read(cx), now_ms());
        if !hub.answered && hub.unsynced.is_none() {
            return;
        }
        let setup = self.setup.read(cx);
        let calendar = if setup.known {
            setup.rows().iter().any(|r| r.id.starts_with(CALENDAR))
        } else {
            self.trouble.calendar
        };
        let seen = (hub.unsynced.is_some(), hub.full(now).map(|f| f.accounts), calendar);
        self.trouble.see(seen, now);
        if self.named || seen.0 {
            return;
        }
        self.named = true;
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_executor().spawn(async move { api.mordin_mac() }).await;
            let _ = this.update(cx, |h, _| match got {
                Ok(name) if !name.is_empty() && name != h.kept.mac => {
                    h.kept.mac = name;
                    h.kept.save(now_ms());
                }
                Ok(_) => {}
                // Asked again after the next sync.
                Err(_) => h.named = false,
            });
        })
        .detach();
    }
}
