// The server's ops routes: usage, MCP servers and connectors, pull requests and deploys. Routes read the chat's
// folder, so they carry `chat`.
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::Api;
use crate::ops::data::{
    ConnectorGroup, DeployBranch, DeployStatus, DeployVersion, McpRow, MergedPull, PullChat, PullDetail, PullEvent,
    PullRequest, PullReview, UsageReport,
};

const WAIT: Duration = Duration::from_secs(30);
// A probe starts every configured server and gh can be slow; both stay under two minutes.
const SLOW: Duration = Duration::from_secs(90);
// Making a folder for a branch installs what the project needs.
const FOLDER: Duration = Duration::from_secs(300);

fn parse<T: DeserializeOwned>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| e.to_string())
}

impl Api {
    // GET /api/update: `{app, built}`, the desktop app's build state on this Mac.
    pub fn app_update(&self) -> Result<Value, String> {
        self.json_call("GET", "/api/update", &[], &Value::Null, Duration::from_secs(10))
    }

    pub fn app_build(&self) -> Result<Value, String> {
        self.json_call(
            "POST",
            "/api/update",
            &[("app", "1")],
            &Value::Null,
            Duration::from_secs(10),
        )
    }

    pub fn usage(&self) -> Result<UsageReport, String> {
        parse(self.json_call("GET", "/api/usage", &[("days", "30")], &Value::Null, SLOW)?)
    }

    pub fn account_labels(&self) -> Result<Value, String> {
        let v = self.json_call("GET", "/api/settings", &[], &Value::Null, WAIT)?;
        Ok(v["accountLabels"].clone())
    }

    // GET /api/mcp/probe: the configured servers, or `{error}` when the probe failed.
    pub fn mcp_probe(&self, chat: &str, refresh: bool) -> Result<Vec<McpRow>, String> {
        let q = [("chat", chat), ("refresh", if refresh { "1" } else { "" })];
        let v = self.json_call("GET", "/api/mcp/probe", &q, &Value::Null, SLOW)?;
        match v["error"].as_str() {
            Some(e) => Err(e.to_string()),
            None => parse(v),
        }
    }

    pub fn mcp_connectors(&self, chat: &str, refresh: bool) -> Result<Vec<ConnectorGroup>, String> {
        let q = [("chat", chat), ("refresh", if refresh { "1" } else { "" })];
        parse(self.json_call("GET", "/api/mcp/connectors", &q, &Value::Null, SLOW)?)
    }

    pub fn mcp_groups(&self) -> Result<Value, String> {
        self.json_call("GET", "/api/mcp/groups", &[], &Value::Null, WAIT)
    }

    pub fn mcp_group_save(&self, chat: &str, service: &str, group: &str) -> Result<Value, String> {
        let body = json!({ "service": service, "group": group });
        self.json_call("POST", "/api/mcp/groups", &[("chat", chat)], &body, WAIT)
    }

    // POST /api/mcp/login: whether there is an OAuth page. Mekk's server opens it itself, in Chrome on its own Mac,
    // where the login's callback listens.
    pub fn mcp_login(&self, chat: &str, name: &str) -> Result<bool, String> {
        let v = self.json_call(
            "POST",
            "/api/mcp/login",
            &[("chat", chat), ("name", name)],
            &Value::Null,
            SLOW,
        )?;
        Ok(v["authUrl"].is_string())
    }

    pub fn gh_prs(&self, chat: &str, fresh: bool) -> Result<Vec<PullRequest>, String> {
        let q = [("chat", chat), ("fresh", if fresh { "1" } else { "" })];
        parse(self.json_call("GET", "/api/gh/prs", &q, &Value::Null, SLOW)?)
    }

    pub fn gh_pr(&self, chat: &str, number: u64) -> Result<PullDetail, String> {
        let path = format!("/api/gh/pr/{number}");
        parse(self.json_call("GET", &path, &[("chat", chat)], &Value::Null, SLOW)?)
    }

    // GET /api/gh/pr/:n/head: the newest commit in it, and when your review changed last.
    pub fn gh_head(&self, chat: &str, number: u64) -> Result<(String, u64), String> {
        let path = format!("/api/gh/pr/{number}/head");
        let v = self.json_call("GET", &path, &[("chat", chat)], &Value::Null, SLOW)?;
        let sha = v["sha"].as_str().unwrap_or_default().to_owned();
        Ok((sha, v["changed"].as_u64().unwrap_or_default()))
    }

    // Changes one thing in the review that the server keeps: mark, seen, text, comment, uncomment or asked.
    pub fn gh_keep(&self, chat: &str, number: u64, act: &str, body: &Value) -> Result<PullReview, String> {
        let path = format!("/api/gh/pr/{number}/{act}");
        parse(self.json_call("POST", &path, &[("chat", chat)], body, SLOW)?)
    }

    // A review that did not get through answers with `failed`. An error is for a commit that was not read.
    pub fn gh_send(
        &self,
        chat: &str,
        number: u64,
        event: PullEvent,
        sha: &str,
        text: &str,
    ) -> Result<PullReview, String> {
        self.gh_keep(
            chat,
            number,
            "send",
            &json!({ "event": event, "sha": sha, "text": text }),
        )
    }

    pub fn gh_merge(&self, chat: &str, number: u64, method: &str, sha: &str) -> Result<MergedPull, String> {
        let path = format!("/api/gh/pr/{number}/merge");
        let body = json!({ "method": method, "sha": sha });
        parse(self.json_call("POST", &path, &[("chat", chat)], &body, SLOW)?)
    }

    // POST /api/gh/pr/:n/fix reads the logs of the failed checks, and makes a folder for the branch when it is in none.
    pub fn gh_fix(&self, chat: &str, number: u64) -> Result<PullChat, String> {
        let path = format!("/api/gh/pr/{number}/fix");
        parse(self.json_call("POST", &path, &[("chat", chat)], &json!({}), FOLDER)?)
    }

    // POST /api/gh/pr/:n/open puts the branch in a new folder of its own.
    pub fn gh_open(&self, chat: &str, number: u64) -> Result<PullChat, String> {
        let path = format!("/api/gh/pr/{number}/open");
        parse(self.json_call("POST", &path, &[("chat", chat)], &Value::Null, FOLDER)?)
    }

    // GET /api/deploy/status: the app's environments, or `{error}` (no deploy app, no access).
    pub fn deploy_status(&self, chat: &str, app: &str) -> Result<DeployStatus, String> {
        let v = self.json_call(
            "GET",
            "/api/deploy/status",
            &[("chat", chat), ("app", app)],
            &Value::Null,
            SLOW,
        )?;
        match v["error"].as_str() {
            Some(e) => Err(e.to_string()),
            None => parse(v),
        }
    }

    // What a deploy of `reference` (main when empty) would send, and what to ask first. `seen` is the main the page shows:
    // with another one on GitHub there is no question, only why.
    pub fn deploy_version(&self, chat: &str, app: &str, to: &DeployTo) -> Result<DeployVersion, String> {
        let query = [
            ("chat", chat),
            ("app", app),
            ("env", to.env.as_str()),
            ("ref", to.reference.as_str()),
            ("seen", to.seen.as_str()),
        ];
        parse(self.json_call("GET", "/api/deploy/version", &query, &Value::Null, SLOW)?)
    }

    pub fn deploy_run(&self, chat: &str, app: &str, env: &str, v: &DeployVersion) -> Result<(), String> {
        let body = json!({ "app": app, "env": env, "ref": v.reference, "sha": v.sha, "checks": v.checks });
        self.json_call("POST", "/api/deploy/run", &[("chat", chat)], &body, SLOW)?;
        Ok(())
    }

    pub fn deploy_rollback(&self, chat: &str, app: &str, env: &str, sha: &str) -> Result<(), String> {
        let body = json!({ "app": app, "env": env, "sha": sha });
        self.json_call("POST", "/api/deploy/rollback", &[("chat", chat)], &body, SLOW)?;
        Ok(())
    }

    // The branches that changed last, or those on GitHub that have `q` in their name.
    pub fn deploy_branches(&self, chat: &str, app: &str, q: &str) -> Result<Vec<DeployBranch>, String> {
        let query = [("chat", chat), ("app", app), ("q", q)];
        let mut v = self.json_call("GET", "/api/deploy/branches", &query, &Value::Null, SLOW)?;
        parse(v["branches"].take())
    }

    // A folder of its own made from main, and what a chat there has to repair.
    pub fn deploy_fix(&self, chat: &str, app: &str) -> Result<PullChat, String> {
        let body = json!({ "app": app });
        parse(self.json_call("POST", "/api/deploy/fix", &[("chat", chat)], &body, FOLDER)?)
    }
}

// Where a deploy would go, and of what.
pub struct DeployTo {
    pub env: String,
    pub reference: String,
    pub seen: String,
}
