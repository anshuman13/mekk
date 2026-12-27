// The Settings page's routes: public settings, the Mac list and the OpenRouter model choice.
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::Api;
use crate::settings::data::{Connect, NoticeKinds, NoticePage, PublicSettings, Quiet, RouterView};

const WAIT: Duration = Duration::from_secs(30);
// A Mac that sleeps does not answer at all.
const LOOK: Duration = Duration::from_secs(6);
// A catalog refresh asks OpenRouter.
const SLOW: Duration = Duration::from_secs(60);

fn parse<T: DeserializeOwned>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| e.to_string())
}

impl Api {
    pub fn settings(&self) -> Result<PublicSettings, String> {
        parse(self.json_call("GET", "/api/settings", &[], &Value::Null, WAIT)?)
    }

    // POST /api/settings with one field, such as `defaultProvider` or `macLabel`.
    pub fn save_setting(&self, body: Value) -> Result<PublicSettings, String> {
        parse(self.json_call("POST", "/api/settings", &[], &body, WAIT)?)
    }

    pub fn connect(&self) -> Result<Connect, String> {
        parse(self.json_call("GET", "/api/connect", &[], &Value::Null, WAIT)?)
    }

    // Whether this Mac answers, asked for itself and not for the Macs it knows.
    pub fn answers(&self) -> bool {
        self.json_call("GET", "/api/connect", &[("peer", "1")], &Value::Null, LOOK)
            .is_ok()
    }

    pub fn notices(&self) -> Result<NoticePage, String> {
        parse(self.json_call("GET", "/api/quiet", &[], &Value::Null, WAIT)?)
    }

    pub fn save_quiet(&self, quiet: &Quiet) -> Result<NoticePage, String> {
        parse(self.json_call("POST", "/api/quiet", &[], &json!(quiet), WAIT)?)
    }

    pub fn save_notice_kinds(&self, kinds: &NoticeKinds) -> Result<NoticePage, String> {
        parse(self.json_call("POST", "/api/quiet/kinds", &[], &json!(kinds), WAIT)?)
    }

    pub fn router(&self, refresh: bool) -> Result<RouterView, String> {
        let q = [("refresh", if refresh { "1" } else { "" })];
        parse(self.json_call("GET", "/api/openrouter/native", &q, &Value::Null, SLOW)?)
    }

    pub fn save_router(&self, patch: Value) -> Result<(), String> {
        self.json_call("POST", "/api/openrouter/native", &[], &patch, WAIT)
            .map(|_| ())
    }
}
