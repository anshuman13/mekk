// The microphone of the conversation: what you say stands in the field, to read before you send it.
use std::time::Instant;

use gpui_kit::*;

use super::Talk;
use crate::chat::voice::{self, Heard, Listening, Restarts, Words};

pub struct Voice {
    listening: Option<Listening>,
    // The text it put in the field.
    shown: String,
    words: Words,
    _task: Task<()>,
}

impl Talk {
    fn hears(&self) -> bool {
        let on = self.voice.as_ref().and_then(|v| v.listening.as_ref());
        on.is_some_and(Listening::on)
    }

    // Listens through pauses until it is stopped.
    pub(super) fn listen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.note = None;
        self.focus_field(window, cx);
        let task = cx.spawn_in(window, async move |this, cx| {
            let mut restarts = Restarts::default();
            let mut asked = voice::ask().await;
            loop {
                let (tx, rx) = async_channel::unbounded();
                let begun = Instant::now();
                let started = std::mem::replace(&mut asked, Ok(())).and_then(|()| Listening::start(tx));
                if !this.update(cx, |t, cx| t.opened(started, cx)).unwrap_or(false) {
                    break;
                }
                let mut failed = None;
                while let Ok(heard) = rx.recv().await {
                    match heard {
                        Heard::Text { text, ended } => {
                            let _ = this.update_in(cx, |t, window, cx| t.hear(&text, ended, window, cx));
                        }
                        Heard::Failed(e) => {
                            failed = Some(e);
                            break;
                        }
                        Heard::Done => break,
                    }
                }
                let more = this.update(cx, |t, _| {
                    let on = t.hears();
                    if on && !restarts.again(begun.elapsed()) {
                        t.note = Some(failed.unwrap_or_else(|| "Voice input stopped".into()));
                        return false;
                    }
                    if on && let Some(v) = &mut t.voice {
                        // The old microphone closes before the next one opens.
                        v.listening = None;
                    }
                    on
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
            let _ = this.update(cx, |t, cx| {
                t.voice = None;
                cx.notify();
            });
        });
        self.voice = Some(Voice {
            listening: None,
            shown: String::new(),
            words: Words::default(),
            _task: task,
        });
        cx.notify();
    }

    fn opened(&mut self, started: Result<Listening, String>, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let text = self.input.read(cx).value().to_string();
        match (started, &mut self.voice) {
            (Ok(l), Some(v)) => {
                v.listening = Some(l);
                v.words = Words::after(&text);
                v.shown = text;
                true
            }
            (Err(e), _) => {
                self.note = Some(e);
                false
            }
            _ => false,
        }
    }

    fn hear(&mut self, text: &str, ended: bool, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.input.read(cx).value().to_string();
        let Some(v) = &mut self.voice else { return };
        if now != v.shown {
            v.words.edited(&now);
        }
        let text = v.words.hear(text, ended);
        v.shown.clone_from(&text);
        if text != now {
            self.input.update(cx, |i, cx| {
                let end = text.len();
                i.set_value(text, window, cx);
                i.set_selected_range(end..end, cx);
            });
        }
    }
}
