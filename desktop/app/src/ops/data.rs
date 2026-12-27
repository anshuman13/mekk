// Wire shapes of the ops routes: usage, MCP servers and connectors, pull requests and deploys.
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    pub pct: f64,
    pub resets_at: Option<i64>,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UsageExtra {
    pub enabled: bool,
    pub limit: Option<f64>,
    pub used: Option<f64>,
    pub pct: Option<f64>,
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageLatest {
    pub five_hour: Option<UsageWindow>,
    pub week: Option<UsageWindow>,
    #[serde(default)]
    pub models: Vec<UsageWindow>,
    pub extra: Option<UsageExtra>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsagePoint {
    pub at: i64,
    pub five_hour: Option<f64>,
    pub week: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageDay {
    pub day: String,
    pub input: f64,
    pub output: f64,
    pub cache_write: f64,
    pub cache_read: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UsageAccount {
    pub account: String,
    pub name: String,
    pub latest: Option<UsageLatest>,
    #[serde(default)]
    pub series: Vec<UsagePoint>,
    #[serde(default)]
    pub days: Vec<UsageDay>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UsageReport {
    #[serde(default)]
    pub accounts: Vec<UsageAccount>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpTool {
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub read_only: bool,
    pub input_schema: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Connector {
    pub id: String,
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ConnectorGroup {
    pub label: String,
    pub account: Option<String>,
    #[serde(default)]
    pub connectors: Vec<Connector>,
}

// An MCP server row: McpServer with web's `live`, `account`, `connector` and `source` (mcpHelpers `Row`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct McpRow {
    pub name: String,
    pub status: String,
    pub scope: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub command: Option<String>,
    pub error: Option<String>,
    pub tools: Option<Vec<McpTool>>,
    #[serde(default)]
    pub live: bool,
    // Mekk does not start it, and these words say why.
    pub blocked: Option<String>,
    pub account: Option<String>,
    pub connector: Option<Connector>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckState {
    Success,
    Failure,
    Pending,
    None,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub branch: String,
    pub draft: bool,
    pub review: String,
    pub checks: CheckState,
    pub updated_at: String,
    pub url: String,
    #[serde(default)]
    pub additions: u64,
    #[serde(default)]
    pub deletions: u64,
    #[serde(default)]
    pub mine: bool,
    #[serde(default)]
    pub review_requested: bool,
    pub repo: Option<String>,
    #[serde(default)]
    pub conflicts: bool,
    // MERGED or CLOSED, None while it is open.
    pub state: Option<String>,
    // A folder of its project, and the project's name.
    #[serde(default)]
    pub dir: String,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub group: PullGroup,
    // What stopped it.
    pub why: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PullGroup {
    Review,
    Stopped,
    Ready,
    Waiting,
    #[default]
    Others,
    Done,
}

// Which pull request: a folder of its project, its number, and the open chat when that is in the folder.
#[derive(Debug, Clone, PartialEq)]
pub struct PullAt {
    pub dir: String,
    pub number: u64,
    pub chat: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PullProject {
    pub dir: String,
    pub name: String,
}

// The pull requests of all projects. `error` is about those that could not be read.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PullList {
    pub pulls: Vec<PullRequest>,
    #[serde(default)]
    pub projects: Vec<PullProject>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PersonState {
    Waiting,
    Approved,
    Changes,
    Commented,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullPerson {
    pub name: String,
    #[serde(default)]
    pub you: bool,
    pub state: PersonState,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullMoment {
    // opened, asked, approved, changes, merged, closed or reopened.
    pub kind: String,
    pub text: String,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PullStep {
    Checks,
    Conflicts,
    Running,
    Review,
    Draft,
    #[default]
    Ready,
    Merged,
    Closed,
}

// What keeps it from being merged, or that it is over.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PullStand {
    pub step: PullStep,
    pub title: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrCheck {
    pub name: String,
    pub state: CheckState,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrReview {
    pub author: String,
    pub state: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrFile {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
    // Another one means that a file you read is open again.
    #[serde(default)]
    pub hash: String,
    // Only when it is too long to show whole: how many lines it has, and how many of them are here.
    pub lines: Option<usize>,
    pub shown: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrCommit {
    pub oid: String,
    pub message: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PullSide {
    Left,
    #[default]
    Right,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ThreadComment {
    pub author: String,
    pub text: String,
    pub at: String,
    #[serde(default)]
    pub mine: bool,
}

// Comments on a line on GitHub. `line` is 0 when the line is no longer in the change.
#[derive(Debug, Clone, Deserialize)]
pub struct PullThread {
    pub id: String,
    pub path: String,
    pub line: usize,
    pub side: PullSide,
    pub solved: bool,
    pub comments: Vec<ThreadComment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullEvent {
    Approve,
    RequestChanges,
    Comment,
}

// What you wrote and did not send yet. `where` and `note` are the server's words for its place and how it stands.
#[derive(Debug, Clone, Deserialize)]
pub struct PullComment {
    pub id: String,
    pub path: String,
    pub line: usize,
    pub side: PullSide,
    pub text: String,
    // The thread it answers.
    pub reply: Option<String>,
    #[serde(default)]
    pub gone: bool,
    #[serde(rename = "where")]
    pub place: String,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PullAct {
    Read,
    On,
    New,
    Finish,
    Merge,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullButton {
    pub act: PullAct,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullNewer {
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullAsks {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullFailed {
    // open: a review that you began on GitHub blocks it.
    pub why: String,
    pub text: String,
    pub event: PullEvent,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullSent {
    pub event: PullEvent,
    pub sha: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullAgent {
    pub text: String,
    pub chat: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PullRows {
    pub checks: String,
    pub comments: String,
    pub agent: Option<PullAgent>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PullMerge {
    // Something is in the way, so Cancel is the main button.
    pub stops: bool,
    pub text: String,
    // The way picked last for the project.
    pub way: String,
}

// Your review of one pull request, in the words of the server. It is the answer to each write.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PullReview {
    // The commit these words are about.
    pub sha: String,
    // When you changed it last, on any device.
    pub changed: u64,
    pub mine: bool,
    pub line: String,
    pub button: Option<PullButton>,
    // Beside the main one, on your own pull request.
    pub also: Option<PullButton>,
    // The question before a merge, None once it is merged or closed.
    pub merge: Option<PullMerge>,
    pub read: Vec<String>,
    pub opened: Vec<String>,
    pub newer: Option<PullNewer>,
    pub text: String,
    pub comments: Vec<PullComment>,
    pub summary: String,
    // The question before Approve, None when all is read.
    pub approve: Option<PullAsks>,
    pub failed: Option<PullFailed>,
    pub sent: Option<PullSent>,
    pub rows: PullRows,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullDetail {
    #[serde(default)]
    pub sha: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub checks: Vec<PrCheck>,
    #[serde(default)]
    pub reviews: Vec<PrReview>,
    #[serde(default)]
    pub files: Vec<PrFile>,
    #[serde(default)]
    pub commits: Vec<PrCommit>,
    #[serde(default)]
    pub diff: String,
    #[serde(default)]
    pub threads: Vec<PullThread>,
    #[serde(default)]
    pub review: PullReview,
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub conflicts: bool,
    // GitHub merges it once nothing stands in the way.
    #[serde(default)]
    pub auto: bool,
    #[serde(default)]
    pub people: Vec<PullPerson>,
    #[serde(default)]
    pub moments: Vec<PullMoment>,
    #[serde(default)]
    pub stand: PullStand,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MergedPull {
    pub base: String,
    // It can go to customers from there.
    pub live: bool,
    // Its branch is gone on GitHub.
    #[serde(default)]
    pub removed: bool,
    // Mekk made its folder, and removes it once the chat there is quiet.
    #[serde(default)]
    pub folder: bool,
}

// The folder and prompt of a chat for a pull request.
#[derive(Debug, Clone, Deserialize)]
pub struct PullChat {
    pub cwd: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployRecord {
    pub sha: String,
    // The branch that was sent, empty when nothing says it.
    pub branch: String,
    pub state: String,
    pub at: String,
    // When its last status came: when it was out, for one that worked.
    pub changed: String,
    pub by: String,
    pub mine: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepState {
    Done,
    Running,
    Todo,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeployStep {
    pub name: String,
    pub state: StepState,
}

// The deploy on its way to a place.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployRunning {
    pub title: String,
    pub at: String,
    pub by: String,
    pub mine: bool,
    pub steps: Vec<DeployStep>,
}

// The newest deploy when it failed, or when nothing was heard of it for an hour.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployFailed {
    pub at: String,
    pub step: String,
    pub why: String,
    pub url: String,
    pub silent: bool,
    // What the service said last, oldest first.
    pub lines: Vec<DeployLine>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployLine {
    pub at: String,
    pub text: String,
}

// How many changes there are, and the newest of them.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployNews {
    pub count: usize,
    pub changes: Vec<DeployChange>,
}

// An earlier version was put back and still runs: when, by whom, and what went with it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployTaken {
    pub at: String,
    pub by: String,
    pub mine: bool,
    pub count: usize,
    pub changes: Vec<DeployChange>,
}

// The deploy file has a mistake, so nothing can go out.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployBroken {
    pub says: String,
    pub near: String,
    pub ask: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DeployEnv {
    pub name: String,
    // Its plain name, and that name inside a sentence.
    pub place: String,
    pub words: String,
    // Customers use it, so only main goes there.
    pub production: bool,
    pub default_branch_only: bool,
    pub deployed: Option<DeployRecord>,
    pub rollback_to: Option<DeployRecord>,
    // When the later versions went out that were taken back, so they are not the one to put back.
    pub skipped: Vec<String>,
    pub history: Vec<DeployRecord>,
    // How many deploys in a row failed after the one that runs now.
    pub failures: usize,
    // What Put back takes away; none when GitHub cannot say.
    pub leaves: Option<DeployNews>,
    pub taken: Option<DeployTaken>,
    // How many changes main has that are not out here, and the newest of them; none when GitHub cannot say.
    pub behind: Option<usize>,
    pub changes: Vec<DeployChange>,
    // Where it answers, empty when GitHub does not know it.
    pub address: String,
    pub running: Option<DeployRunning>,
    pub failed: Option<DeployFailed>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployChange {
    pub title: String,
    pub by: String,
    pub at: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChecksState {
    Passed,
    Failed,
    Running,
    #[default]
    None,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployChecks {
    pub state: ChecksState,
    pub text: String,
}

// What a deploy would send, and the question before it. careful: Cancel is the safe answer.
#[derive(Debug, Clone, Deserialize)]
pub struct DeployVersion {
    #[serde(rename = "ref")]
    pub reference: String,
    pub sha: String,
    pub question: String,
    pub detail: String,
    pub action: String,
    pub careful: bool,
    pub checks: ChecksState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LiveAct {
    Deploy,
    Fix,
}

// What Going live says of one production place, in the words of the server.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployLive {
    pub env: String,
    pub title: String,
    pub checks: DeployChecks,
    pub act: Option<LiveAct>,
    pub button: String,
}

// A branch that can go to a place, or the commit that was pasted.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployBranch {
    #[serde(rename = "ref")]
    pub reference: String,
    pub title: String,
    pub at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DeployHead {
    pub sha: String,
    pub branch: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DeployStatus {
    pub apps: Vec<String>,
    pub app: String,
    pub service_url: String,
    pub head: DeployHead,
    pub envs: Vec<DeployEnv>,
    // None for a project without a production place.
    pub live: Option<DeployLive>,
    // GitHub does not answer: when this was read.
    pub as_of: Option<String>,
    pub broken: Option<DeployBroken>,
}

impl DeployStatus {
    // Nothing can be sent from what it says.
    pub fn stuck(&self) -> bool {
        self.as_of.is_some() || self.broken.is_some()
    }
}
