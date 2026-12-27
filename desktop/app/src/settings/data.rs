// The settings routes' replies: `/api/settings`, `/api/connect`, `/api/openrouter/native`, `/api/setup/accounts` and `/api/quiet`.
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProviderOption {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PublicSettings {
    pub providers: Vec<ProviderOption>,
    pub default_provider: Option<String>,
    pub mac_label: Option<String>,
    pub personal_root: Option<String>,
    // A deploy service is set up, so Going live has something to show.
    pub deploy: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Mac {
    pub name: String,
    pub url: String,
    pub running: u32,
    #[serde(rename = "self")]
    pub here: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Connect {
    pub hostname: String,
    pub running: u32,
    pub macs: Vec<Mac>,
    pub netbird: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct RouterChoice {
    pub id: String,
    pub billing: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RouterModel {
    pub id: String,
    pub billing: String,
    pub context: Option<u64>,
    pub tools: bool,
    // Dollars for one token, as text.
    pub pricing: Value,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RouterCatalog {
    #[serde(rename = "fetchedAt")]
    pub fetched_at: Option<i64>,
    pub stale: bool,
    pub models: Vec<RouterModel>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RouterView {
    pub has_key: bool,
    // The open chats that stop without a key.
    pub chats: usize,
    pub favorites: Vec<String>,
    pub selection: Option<RouterChoice>,
    pub catalog: RouterCatalog,
}

// `ClaudeAccounts` in shared/workspace/setup.ts. No Debug: it holds emails, which never go to a log.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct ClaudeAccounts {
    pub mac: String,
    pub accounts: Vec<ClaudeAccount>,
    // The ChatGPT account, which Codex uses.
    pub codex: Option<ClaudeAccount>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClaudeAccount {
    // The login id for `POST /api/signin`.
    pub id: String,
    pub slot: String,
    pub state: String,
    pub email: Option<String>,
    pub org: Option<String>,
    pub same: Option<String>,
    pub full_until: Option<i64>,
    pub left: Option<Left>,
    // The chats and routines that go on once it is signed in again.
    pub waiting: Vec<WaitingChat>,
    // Its program is not on this Mac yet.
    pub install: bool,
}

// What is left of the next 5 hours and the week, in percent.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Left {
    pub hours: Option<u32>,
    pub week: Option<u32>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct WaitingChat {
    pub title: String,
    pub routine: bool,
}

// `GET /api/quiet` (server/src/http/quietRoutes.ts). waits: which devices still have older hours, as a sentence.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NoticePage {
    pub quiet: Quiet,
    pub waits: String,
    pub kinds: NoticeKinds,
}

// The hours of `Quiet` in shared/quiet.ts, as a change sends them: the server says when it was made.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Quiet {
    pub on: bool,
    pub from: u32,
    pub to: u32,
    pub ring: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct NoticeKinds {
    pub needs: bool,
    pub finished: bool,
    pub failed: bool,
}
