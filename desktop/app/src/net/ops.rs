// The server's ops routes: usage, MCP servers and connectors, pull requests and deploys. Routes read the chat's
// folder, so they carry `chat`.
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::Api;
use crate::ops::data::{
    ConnectorGroup, DeployBranch, DeployStatus, DeployVersion, McpRow, MergedPull, PullAt, PullChat, PullDetail,
    PullEvent, PullList, PullReview, UsageReport,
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

    // Turns an app of the provider on or off, for every session.
    pub fn mcp_connector_set(&self, chat: &str, id: &str, enabled: bool) -> Result<Value, String> {
        let body = serde_json::json!({ "id": id, "enabled": enabled });
        self.json_call("POST", "/api/mcp/connectors", &[("chat", chat)], &body, SLOW)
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

    // GET /api/gh/pulls: those of all projects.
    pub fn gh_pulls(&self, fresh: bool) -> Result<PullList, String> {
        let q = [("fresh", if fresh { "1" } else { "" })];
        parse(self.json_call("GET", "/api/gh/pulls", &q[usize::from(!fresh)..], &Value::Null, SLOW)?)
    }

    fn gh_get(&self, at: &PullAt, what: &str, more: &[(&str, &str)]) -> Result<Value, String> {
        let path = format!("/api/gh/pr/{}{what}", at.number);
        let q = [&[("dir", at.dir.as_str()), ("chat", at.chat.as_str())], more].concat();
        self.json_call("GET", &path, &q, &Value::Null, SLOW)
    }

    fn gh_post(&self, at: &PullAt, act: &str, body: &Value, wait: Duration) -> Result<Value, String> {
        let path = format!("/api/gh/pr/{}/{act}", at.number);
        let q = [("dir", at.dir.as_str()), ("chat", at.chat.as_str())];
        self.json_call("POST", &path, &q, body, wait)
    }

    pub fn gh_pr(&self, at: &PullAt) -> Result<PullDetail, String> {
        parse(self.gh_get(at, "", &[])?)
    }

    // The newest commit in it, and when your review changed last.
    pub fn gh_head(&self, at: &PullAt) -> Result<(String, u64), String> {
        let v = self.gh_get(at, "/head", &[])?;
        let sha = v["sha"].as_str().unwrap_or_default().to_owned();
        Ok((sha, v["changed"].as_u64().unwrap_or_default()))
    }

    // The text of a file at a commit, for the lines that a patch leaves out.
    pub fn gh_file(&self, at: &PullAt, path: &str, sha: &str) -> Result<String, String> {
        let v = self.gh_get(at, "/file", &[("path", path), ("sha", sha)])?;
        Ok(v["content"].as_str().unwrap_or_default().to_owned())
    }

    // What one of its commits changed, as a patch.
    pub fn gh_commit(&self, at: &PullAt, sha: &str) -> Result<String, String> {
        let v = self.gh_get(at, "/commit", &[("sha", sha)])?;
        Ok(v["diff"].as_str().unwrap_or_default().to_owned())
    }

    // Who can be asked for a review.
    pub fn gh_people(&self, dir: &str) -> Result<Vec<String>, String> {
        self.people(("dir", dir))
    }

    // The same for the project of a chat.
    pub fn reviewers(&self, chat: &str) -> Result<Vec<String>, String> {
        self.people(("chat", chat))
    }

    fn people(&self, of: (&str, &str)) -> Result<Vec<String>, String> {
        let v = self.json_call("GET", "/api/gh/people", &[of], &Value::Null, SLOW)?;
        parse(v["people"].clone())
    }

    // Changes one thing in the review that the server keeps: mark, seen, text, comment, uncomment or asked.
    pub fn gh_keep(&self, at: &PullAt, act: &str, body: &Value) -> Result<PullReview, String> {
        parse(self.gh_post(at, act, body, SLOW)?)
    }

    // Goes to GitHub at once: edit, close, ask-for, say, reply, rerun or auto.
    pub fn gh_do(&self, at: &PullAt, act: &str, body: &Value) -> Result<(), String> {
        self.gh_post(at, act, body, SLOW).map(|_| ())
    }

    // A review that did not get through answers with `failed`. An error is for a commit that was not read.
    pub fn gh_send(&self, at: &PullAt, event: PullEvent, sha: &str, text: &str) -> Result<PullReview, String> {
        self.gh_keep(at, "send", &json!({ "event": event, "sha": sha, "text": text }))
    }

    pub fn gh_merge(&self, at: &PullAt, method: &str, sha: &str) -> Result<MergedPull, String> {
        parse(self.gh_post(at, "merge", &json!({ "method": method, "sha": sha }), SLOW)?)
    }

    // The folder and the text of a new chat. `fix` reads the logs of the failed checks, `solve` is about its conflicts and
    // `open` only opens the branch. Each makes a folder for the branch when it is in none.
    pub fn gh_chat(&self, at: &PullAt, act: &str, body: &Value) -> Result<PullChat, String> {
        parse(self.gh_post(at, act, body, FOLDER)?)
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
