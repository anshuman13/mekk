// The server's finance routes: the portfolio, market, world and personal data, a stock or instrument page, sync, the
// watchlist and changes to My finances.
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::Api;
use super::api::{reply_text, wrote};

const WAIT: Duration = Duration::from_secs(30);
// The server gives a question to IB up after 2 minutes; a little more, so that its reason arrives.
const IB_WAIT: Duration = Duration::from_secs(130);

// What one statement added, and what it did to the total.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Added {
    pub added: usize,
    pub skipped: usize,
    pub total: String,
}

impl Api {
    // GET a finance route into its shape.
    pub fn finance_get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, &str)]) -> Result<T, String> {
        serde_json::from_value(self.json_call("GET", path, query, &Value::Null, WAIT)?).map_err(|e| e.to_string())
    }

    // POST /api/finance/sync (with `view=markets` for the world view): the message to show.
    pub fn finance_sync(&self, markets: bool) -> Result<String, String> {
        let q: &[(&str, &str)] = if markets { &[("view", "markets")] } else { &[] };
        let v = self.json_call("POST", "/api/finance/sync", q, &Value::Null, WAIT)?;
        Ok(v["message"].as_str().unwrap_or("Sync started").to_string())
    }

    // POST /api/finance/personal: one change to My finances, answered with all of it as it is now.
    pub fn finance_personal<T: DeserializeOwned>(&self, change: &Value) -> Result<T, String> {
        let mut v = self.json_call("POST", "/api/finance/personal", &[], change, WAIT)?;
        serde_json::from_value(v["data"].take()).map_err(|e| e.to_string())
    }

    // GET /api/finance/search?q=: what IB has for the words.
    pub fn finance_search<T: DeserializeOwned>(&self, words: &str) -> Result<T, String> {
        let v = self.json_call("GET", "/api/finance/search", &[("q", words)], &Value::Null, IB_WAIT)?;
        serde_json::from_value(v).map_err(|e| e.to_string())
    }

    // POST /api/finance/watchlist with what a search found: whether it was not on the list yet.
    pub fn finance_watch(&self, hit: &Value) -> Result<bool, String> {
        let v = self.json_call("POST", "/api/finance/watchlist", &[], hit, WAIT)?;
        Ok(v["added"].as_array().is_some_and(|a| !a.is_empty()))
    }

    // POST /api/finance/upload?name=: an IB activity statement as CSV, answered with what was new in it. With `ask` a file
    // of an account that is not here yet is refused.
    pub fn finance_upload(&self, name: &str, csv: &[u8], ask: bool) -> Result<Added, String> {
        let query = [("name", name), ("ask", if ask { "1" } else { "0" })];
        let sent = self
            .agent
            .post(&self.url("/api/finance/upload", &query))
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(IB_WAIT))
            .build()
            .header("content-type", "text/csv")
            .send(csv);
        let text = wrote(sent).and_then(reply_text).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    // POST /api/finance/personal/import: a payslip read from a file, which the server does not keep: how many are new.
    pub fn finance_payslip(&self, name: &str, data: &str, password: &str) -> Result<u64, String> {
        let body = json!({ "name": name, "data": data, "password": password });
        let v = self.json_call("POST", "/api/finance/personal/import", &[], &body, IB_WAIT)?;
        let n = |key: &str| v[key].as_u64().unwrap_or(0);
        Ok(n("added") + n("replaced") + n("annual"))
    }

    // POST /api/finance/options?symbol=: a watched stock's options read from IB now, None when it has none.
    pub fn finance_options<T: DeserializeOwned>(&self, symbol: &str) -> Result<Option<T>, String> {
        let query = [("symbol", symbol)];
        let mut v = self.json_call("POST", "/api/finance/options", &query, &Value::Null, IB_WAIT)?;
        serde_json::from_value(v["options"].take()).map_err(|e| e.to_string())
    }

    // DELETE /api/finance/watchlist?symbol=
    pub fn finance_unwatch(&self, symbol: &str) -> Result<(), String> {
        self.json_call(
            "DELETE",
            "/api/finance/watchlist",
            &[("symbol", symbol)],
            &Value::Null,
            WAIT,
        )
        .map(|_| ())
    }
}
