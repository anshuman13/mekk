// The hub through the server's `/api/assistant/` proxy: the sync the local hub copy runs.
use std::time::Duration;

use hubstore::Reply;
use hubstore::sync::{Change, Row, text};
use serde_json::{Value, json};

use super::Api;
use super::api::{error_text, read};

use crate::hub::heard::{SaidHit, Span, Spot};
use crate::hub::home::Elsewhere;

const SYNC_TIMEOUT: Duration = Duration::from_secs(30);

impl Api {
    // GET /api/waiting/others: the chats that wait on the other Macs, and what ended on all of them.
    pub fn waits_elsewhere(&self) -> Result<Elsewhere, String> {
        let got = self.json_call("GET", "/api/waiting/others", &[], &Value::Null, Duration::from_secs(10))?;
        serde_json::from_value(got).map_err(|e| e.to_string())
    }

    // POST /api/waiting/press: a button of such a chat. The server keeps it while that Mac is away.
    pub fn press_elsewhere(&self, row: &str, request: &str, button: &str) -> Result<(), String> {
        let body = json!({ "row": row, "request": request, "button": button });
        self.json_call("POST", "/api/waiting/press", &[], &body, Duration::from_secs(30))
            .map(drop)
    }

    // POST /api/morning/opened: the message of the morning goes from every device.
    pub fn morning_opened(&self) -> Result<(), String> {
        self.json_call(
            "POST",
            "/api/morning/opened",
            &[],
            &Value::Null,
            Duration::from_secs(10),
        )
        .map(drop)
    }

    // POST /api/assistant/sync: pushes `changes` and pulls the page after `since`; a failure carries the hub's error.
    pub fn hub_sync(&self, since: i64, changes: &[Change], full: bool) -> Result<Reply, String> {
        let mut body = json!({ "since": since, "changes": changes, "app": "mac" });
        if full {
            body["full"] = json!(true);
        }
        let sent = self
            .agent
            .post(&self.url("/api/assistant/sync", &[]))
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(SYNC_TIMEOUT))
            .build()
            .header("content-type", "application/json")
            .send(body.to_string());
        let mut r = read(sent).map_err(|e| e.to_string())?;
        let status = r.status().as_u16();
        let text = r
            .body_mut()
            .with_config()
            .limit(256 << 20)
            .read_to_string()
            .map_err(|e| e.to_string())?;
        if status >= 400 {
            return Err(error_text(status, &text));
        }
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }
}

impl Api {
    // GET /api/assistant/transcript: a meeting's transcript text, None when the hub keeps none (404).
    pub fn hub_transcript(&self, profile: &str, id: &str) -> Result<Option<String>, String> {
        let url = self.url("/api/assistant/transcript", &[("profile", profile), ("id", id)]);
        let sent = self
            .agent
            .get(&url)
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(15)))
            .build()
            .call();
        let mut r = read(sent).map_err(|e| e.to_string())?;
        let status = r.status().as_u16();
        if status == 404 {
            return Ok(None);
        }
        let body = r
            .body_mut()
            .with_config()
            .limit(64 << 20)
            .read_to_string()
            .map_err(|e| e.to_string())?;
        if status >= 400 {
            return Err(error_text(status, &body));
        }
        let v: Value = serde_json::from_str(&body).unwrap_or_default();
        Ok(v["text"].as_str().map(str::to_owned))
    }
}

impl Api {
    // GET /api/assistant/transcripts/search: what the transcripts of the meetings within `span` have, in the hub's order.
    pub fn hub_transcript_search(&self, q: &str, span: Span) -> Result<Vec<SaidHit>, String> {
        let (from, to) = span.unwrap_or_default();
        let (from, to) = (from.to_string(), to.to_string());
        let mut query = vec![("q", q)];
        if span.is_some() {
            query.extend([("from", from.as_str()), ("to", to.as_str())]);
        }
        let url = self.url("/api/assistant/transcripts/search", &query);
        let sent = self
            .agent
            .get(&url)
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .call();
        let mut r = read(sent).map_err(|e| e.to_string())?;
        let status = r.status().as_u16();
        let body = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
        if status >= 400 {
            return Err(error_text(status, &body));
        }
        let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        Ok(v["hits"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|h| {
                let k = format!(
                    "{}:{}",
                    h["profile"].as_str().unwrap_or(""),
                    h["id"].as_str().unwrap_or("")
                );
                SaidHit {
                    meeting: k,
                    snippet: h["snippet"].as_str().unwrap_or("").to_string(),
                    spot: Spot::read(&h["spot"]),
                }
            })
            .collect())
    }
}

impl Api {
    // POST /api/assistant/transcripts: the hub looks for the meeting's notes once more and writes its summary. Returns how
    // many meetings got one. `kind` is another kind of summary with what it asks for, `notes` writes it from your notes.
    pub fn hub_read_transcript(
        &self,
        profile: &str,
        id: &str,
        kind: Option<(&str, &str)>,
        notes: bool,
    ) -> Result<i64, String> {
        let mut body = json!({ "profile": profile, "id": id });
        if let Some((format, instructions)) = kind {
            body["format"] = json!(format);
            body["instructions"] = json!(instructions);
        }
        if notes {
            body["notes"] = json!(true);
        }
        let v = self.json_call(
            "POST",
            "/api/assistant/transcripts",
            &[],
            &body,
            Duration::from_secs(300),
        )?;
        Ok(v["saved"].as_i64().unwrap_or(0))
    }

    // POST /api/assistant/transcripts/stop: ends the look that runs for this meeting.
    pub fn hub_stop_reading(&self, profile: &str, id: &str) -> Result<(), String> {
        let body = json!({ "profile": profile, "id": id });
        let path = "/api/assistant/transcripts/stop";
        self.json_call("POST", path, &[], &body, Duration::from_secs(30))
            .map(drop)
    }

    // POST /api/assistant/slack/summary: the hub reads Slack and writes a brief; returns the suggested tasks added.
    pub fn hub_summarize_slack(&self) -> Result<i64, String> {
        let v = self.json_call(
            "POST",
            "/api/assistant/slack/summary",
            &[],
            &Value::Null,
            Duration::from_secs(300),
        )?;
        Ok(v["added"].as_i64().unwrap_or(0))
    }
}

// How a reply went, as `status` of the hub's answer says it.
fn not_sent(status: &str) -> Option<&'static str> {
    match status {
        "sent" => None,
        "answered" => Some("Not sent: the thread already has an answer"),
        "changed" => Some("Not sent: the thread changed since the draft"),
        _ => Some("Not sent"),
    }
}

impl Api {
    // Sends my reply to an ask from Slack or mail; an error says why it was not sent.
    pub fn hub_reply(&self, ask: &Row, body: &str, edited: bool) -> Result<(), String> {
        let (id, wait) = (text(ask, "id"), Duration::from_secs(120));
        let v = if text(ask, "source") == "slack" {
            let mut query = vec![("id", id)];
            if edited {
                query.push(("edited", "1"));
            }
            let body = json!({ "text": body });
            self.json_call("POST", "/api/assistant/slack/reply", &query, &body, wait)?
        } else {
            let body = json!({ "profile": text(ask, "profile"), "id": id, "text": body });
            self.json_call("POST", "/api/assistant/gmail/reply", &[], &body, wait)?
        };
        not_sent(v["status"].as_str().unwrap_or_default()).map_or(Ok(()), |why| Err(why.into()))
    }

    // Asks someone else before this reply goes, as its `ask_first` says. `body` is the reply that then says so.
    pub fn hub_ask_first(&self, ask: &Row, body: &str) -> Result<(), String> {
        let (query, wait) = ([("id", text(ask, "id"))], Duration::from_secs(120));
        let body = json!({ "text": body });
        self.json_call("POST", "/api/assistant/slack/ask", &query, &body, wait)
            .map(|_| ())
    }

    // The draft as `words` asks for it, and what changed. The task keeps its own until the answer is saved.
    pub fn hub_change_draft(&self, ask: &Row, draft: &str, words: &str) -> Result<(String, String), String> {
        let body = json!({ "profile": text(ask, "profile"), "id": text(ask, "id"), "draft": draft, "text": words });
        let v = self.json_call(
            "POST",
            "/api/assistant/draft/change",
            &[],
            &body,
            Duration::from_secs(120),
        )?;
        if v["kind"] != "changed" {
            return Err("Mordin could not change this draft".into());
        }
        let word = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
        Ok((word("draft"), word("note")))
    }

    // Stops the run of a routine that is on its way.
    pub fn job_stop(&self, profile: &str, id: &str) -> Result<(), String> {
        let query = [("profile", profile), ("id", id)];
        let wait = Duration::from_secs(30);
        self.json_call("POST", "/api/assistant/jobs/stop", &query, &Value::Null, wait)
            .map(|_| ())
    }

    // New words for a routine that failed. They are saved once you use them.
    pub fn job_fix(&self, profile: &str, id: &str) -> Result<String, String> {
        let query = [("profile", profile), ("id", id)];
        let wait = Duration::from_secs(150);
        let v = self.json_call("POST", "/api/assistant/jobs/fix", &query, &Value::Null, wait)?;
        Ok(v["words"].as_str().unwrap_or_default().to_owned())
    }

    // How Mordin replies in Slack while you are away, and what went out.
    pub fn hub_autopilot(&self) -> Result<Value, String> {
        let wait = Duration::from_secs(15);
        self.json_call("GET", "/api/assistant/autopilot", &[], &Value::Null, wait)
    }

    // Changes only the keys of `patch`, and gives all of it as it is then.
    pub fn hub_set_autopilot(&self, patch: &Value) -> Result<Value, String> {
        let wait = Duration::from_secs(15);
        self.json_call("POST", "/api/assistant/autopilot", &[], patch, wait)
    }

    // GET /api/connect: the name of Mordin's Mac, which can be another one than the Mac in use.
    pub fn mordin_mac(&self) -> Result<String, String> {
        let v = self.json_call("GET", "/api/connect", &[], &Value::Null, Duration::from_secs(15))?;
        Ok(v["hub"].as_str().unwrap_or_default().to_owned())
    }
}

impl Api {
    // GET /api/questions/resolved: the open questions of meetings that you said are answered.
    pub fn answered_questions(&self) -> Result<Vec<String>, String> {
        let text = self
            .get_text(&self.url("/api/questions/resolved", &[]))
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    pub fn answer_question(&self, key: &str) -> Result<(), String> {
        let sent = self
            .agent
            .post(&self.url("/api/questions/resolved", &[("key", key)]))
            .send("");
        read(sent).map(|_| ()).map_err(|e| e.to_string())
    }
}
