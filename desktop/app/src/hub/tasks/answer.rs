// The answer to a question from a person, sent from its task. It waits five seconds, so Undo can still stop it, also
// when the page is left.
use gpui_kit::*;
use hubstore::sync::Row;

use super::parts::task_title;
use crate::held::Unsaved;
use crate::hub::Hub;
use crate::hub::home::draft_of;
use crate::hub::rows::{key, who};
use crate::store::UNDO;

// Under which the typed answer is kept while it is not sent.
pub fn draft_key(k: &str) -> String {
    format!("task:{k}:answer")
}

// An answer that waits, is on its way or was sent.
pub struct Out {
    row: Row,
    pub text: String,
    // Undo cannot stop it any more.
    pub gone: bool,
    _wait: Task<()>,
}

impl Out {
    pub fn says(&self) -> String {
        format!("Sent to {}", who(&self.row))
    }
}

pub enum Went {
    // Undo cannot stop it any more.
    Out,
    // The title of the task and why its answer was not sent.
    Failed(String, String),
}

pub struct Answers {
    hub: Entity<Hub>,
    out: Vec<Out>,
}

impl EventEmitter<Went> for Answers {}

impl Answers {
    pub fn new(hub: Entity<Hub>) -> Self {
        Self { hub, out: Vec::new() }
    }

    pub fn of(&self, k: &str) -> Option<&Out> {
        self.out.iter().find(|o| key(&o.row) == k)
    }

    pub fn send(&mut self, row: Row, text: String, cx: &mut Context<Self>) {
        let k = key(&row);
        self.take_back(&k, cx);
        let wait = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO).await;
            let Ok(Some((api, row, text))) = this.update(cx, |a, cx| {
                cx.emit(Went::Out);
                let out = a.out.iter_mut().find(|o| key(&o.row) == k)?;
                out.gone = true;
                cx.notify();
                let (row, text) = (out.row.clone(), out.text.clone());
                Some((a.hub.read(cx).api(), row, text))
            }) else {
                return;
            };
            let title = task_title(&row);
            let edited = draft_of(&row).as_deref() != Some(text.as_str());
            let got = cx
                .background_executor()
                .spawn(async move { api.hub_reply(&row, &text, edited) })
                .await;
            let _ = this.update(cx, |a, cx| {
                match got {
                    Ok(()) => Unsaved::forget(&draft_key(&k), cx),
                    Err(why) => {
                        a.out.retain(|o| key(&o.row) != k);
                        cx.emit(Went::Failed(title, why));
                    }
                }
                a.hub.update(cx, |h, cx| h.sync(cx));
                cx.notify();
            });
        });
        self.out.push(Out {
            row,
            text,
            gone: false,
            _wait: wait,
        });
        cx.notify();
    }

    pub fn take_back(&mut self, k: &str, cx: &mut Context<Self>) {
        self.out.retain(|o| key(&o.row) != k);
        cx.notify();
    }
}
