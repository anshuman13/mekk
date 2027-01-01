# Models and accounts

## Models

New chats start in Auto mode: the agent asks only before risky actions. A mode
you choose stays with the chat, also after a restart or a long pause; one where nobody chose goes on in Auto. When a browser upload is refused because its
folder is not part of the chat, a card offers Add folder, which adds that folder and tells the agent to retry.

The model menu lists the newest version of each family, models without a version and the current model; the rest are under
More models (desktop) or Older models (phone) (`shared/fixtures/newest-models.json`).

Any chat can ask Fable 5.1 about a hard problem. Each call needs your approval.

A Claude chat or subagent may not run a foreground Bash `sleep` over 5 seconds outside an `until`/`while`/`for` loop;
the call is refused with a hint to poll the real condition or use `run_in_background` (`server/src/agent/claude/sleepGuard.ts`).

**Effort** in the same menu sets how hard the model thinks, from low to max, per chat. New chats start at medium. The composer
shows the current level next to the model.

**OpenRouter** runs new interactive sessions in Mekk once you save a key under Settings > Accounts (on the phone Settings >
OpenRouter) and pick a model. Settings > Models on the desktop and Settings > OpenRouter on the phone list the starred models, the one new
sessions use, the newest of well-known makers and then the rest, each by name with its maker and the price for a million tokens in and
out (`settings/router.rs`, `chat/router/RouterLogic.kt`, `router-models.json`). The search takes a name, a maker or a whole model ID that
is not in the list. On the desktop a row has a star and Use, and one that costs money or whose price is not known asks first and
says what it costs; pointing at a row shows its ID, longest session and tools. On the phone a press opens a sheet with these, Star and Use.
Models for delayed jobs (`:batch`) show only when the search text has "batch". When OpenRouter does not answer the page says so and no model
can be picked. Replace key and Remove key are beside the key on the desktop and in the page's menu on the phone. The Chat settings of an
OpenRouter session have the same list for that session only.
A turn goes on until the work is done, and a message you send meanwhile joins it at the next step. The first line of what the model
thinks shows as a thinking row. Effort is in the same place as in other chats once the chat is open, with the levels of its model. It starts at the
model's own default and is kept with the chat. A model with fewer than two levels shows none.
A turn stops at 200 steps, at $1, or at 2 million tokens when the cost is not told, and when the model is stuck. It says which limit it was,
messages that wait stay waiting, and "Continue" goes on from there. When OpenRouter is busy or the connection is lost it tries again up to 5 times and
the line of the running chat says why it waits and for how long. Without credit it says so at once.
Not there yet: shortening a long chat (it says so, and `/clear` starts fresh), creating files and running commands. Attachments, rewind, MCP
management and unattended jobs are unavailable.
Builds run on tool-capable models: each task edits files, ticks its box and commits tracked changes after your
approval. The agent cannot run checks or create files. A model without tools is refused before the build starts.
Approvals apply once. Turns report tokens and dollar cost when available, also when they fail.

Legacy OpenRouter aliases and the SDK key remain separate in `~/.mekk/openrouter.json`. Existing SDK chats
keep their original route on resume and fork. The SDK cost is unavailable. Codex continues to show Plan.

The native settings endpoint `/api/openrouter/native` keeps a separate key, favorite IDs and default selection in
`~/.mekk/openrouter-private/settings.json` (0600). POST accepts partial updates. A null key removes it.
GET returns configured status and public model metadata cached for five minutes. Use `?refresh=1` to refresh.
A selection pairs an exact ID with explicit billing (`free`, `paid`, or `manual` to acknowledge possible charges
for an unverified chat-only ID). A removed catalog choice needs a new selection. A turn reads
the model list fresh at its start, and then one of at most 5 minutes old. Free choices require a free route and zero prices for every listed charge. Offline results are display-only.

**Codex**: chats can run on the Codex CLI with a ChatGPT plan (`codex app-server`, one process per chat). Sign in once from
Settings > Accounts, which opens the ChatGPT page and shows the code to type there. When Codex is not
on the Mac, Install runs OpenAI's own installer first (`curl -fsSL https://chatgpt.com/codex/install.sh | sh`, into `~/.local/bin`, which it adds to the shell's PATH)
and goes on with the sign-in; Read the docs opens OpenAI's page. Switch account signs in beside the login there is, which stays until the new one
is good (`agent/codex/signIn.ts`); with the login in the keychain it is replaced directly. A Codex chat that is open keeps the account of before until it is opened again.
Device code sign-in may first have to be turned on in ChatGPT's security settings. A login that
was lost also has its row on Home (see [hub.md](hub.md)). Start one by making Codex the provider for new chats. "Start with" in Settings > Models (New sessions use on the phone) sets the provider a session starts on
(`defaultProvider` in settings.json); Fork chat keeps the parent's provider. The
model menu lists Codex's models and the effort menu only the levels the chosen model lists. The permission menu
offers the provider's own modes: Ask me (asks before every edit and command, network off), Auto (never asks, network on) and
Read only (only reads), with no Plan; Plan first for a new chat starts in Read only. Ask me and Auto can also write the
repo's git folder, so commits work. Approval cards work as for Claude (Always allow lasts for the session). Commands, file changes
(shown as edits with diffs) and MCP calls appear as steps; Codex's plan fills the checklist and its reasoning summaries
show as thinking rows. /clear starts a new Codex thread and links the old one as a sub-chat, so /build runs task by task.
A message sent while a turn runs joins that turn (`turn/steer`) instead of stopping it, and pasted images go to Codex as
images. Go on in a new chat and /subtask copy the thread (`thread/fork`, through the reply's turn). Add folder gives each later turn the folders as extra writable roots, saved per thread. The usage bar shows the plan's 5-hour and weekly windows; there is no cost. Go back to before this puts back the files Codex changed with file edits (kept per turn before each edit, in `~/.mekk/codex-files/<thread>/`, so also after a restart); edits made by shell commands are not tracked, and the confirm says so. No stop task. Codex chats are listed with the sessions (marked Codex), reopen with their
transcript, and are kept in `~/.mekk/codex-chats.json`. Codex chats get the same Mekk tools as Claude ones
(status, wiki, data, chat search, report findings, run code, which asks before each run) from a stdio MCP server the host starts for the chat, and the same
instructions; the review buttons send a prompt that ends in report findings, and a plan change reaches the agent
mid-turn. Continue in terminal copies `codex resume <id>` (an OpenRouter chat has no such row). The MCP page of a Codex
chat probes the servers in `~/.codex/config.toml` (read through Codex's own `config/read`) plus `agentview`; Add, Disable and Log in
write that file through Codex (never the `agentview` entry), and the connector rows are the ChatGPT apps, with a toggle and a Sign in
link. Spawned Codex subagents show in All work, also after a reopen. Chat search, Sessions search and @chat mentions find
Codex chats too. Every turn records its tokens, and the Usage page has a Codex section with the plan limits. A scheduled coding job can run on Codex: the job page offers the enabled
providers, and the job chat runs in Codex's own sandbox (worktree and temp folder writable, approval never, network only to the
allowed domains).

## Personal and work Claude accounts

`scripts/claude-alt.sh` sets up `~/.claude-alt` for a work Claude login and `scripts/claude-alt.sh 2` sets up `~/.claude-alt2` for a third
account, next to the personal one in `~/.claude`. Each shares settings, skills, plugins and chat history with `~/.claude` and keeps its own
login. Run the script before the first sign-in, then sign in under Settings > Accounts.

Settings > Accounts on the desktop lists the Claude accounts and ChatGPT of the Mac the app is connected to, which it names, and has the OpenRouter key. Each
shows its email and "62% left" or "Full until 12:10", the lower one of the next 5 hours and the week, and opens its page with the
organisation, Usage, Switch account and Sign out, which asks first. A signed out account stands first with how many sessions and routines wait for it. A routine whose
account is signed out does not run, and runs once you are signed in again. A sign-in is one page: the link is
opened by hand, with Open page or Copy link, in the browser or private window that has that account, the page's code is pasted, and it
ends with the account it got. Two that hold the same email and organisation both say "Same account as Work", and Home
has a Setup row for it.

On the phone, Settings > Accounts has a row per account with its email and the same number, then ChatGPT and
OpenRouter. The organisation is in the row only when two accounts share an email. Only an account that is not signed in has a
button; a tap on another one shows what is left of its limits, Switch account and Sign out. A sign-in is a page of its own ([hub.md](hub.md)).

The list is read when the page opens and after a sign-in (`GET /api/setup/accounts`). Emails are
shown in the apps only, never logged.

A new chat under the `personalRoot` folder starts on
Personal and any other folder on Work; a reopened chat goes back to the account it was last on. Every Ask the agent question opens a new
chat in its profile's own folder: work ones in `~/.mekk/codex-work`, so they get the Work account and the work wiki and data, and
personal ones in `~/.mekk/codex-personal`, which counts as personal (`ASK_DIRS` in `shared/workspace/workspace.ts`).

A chat never changes account by itself. Its own account is the one of its folder (`homeAccount`), also when Work was
signed out later. When that account is full or signed out, the chat waits (`session/account/`):

- One line above the box says until when, with Go on with Personal while that account has room, or Sign in. The message
  under it says "Goes at 12:10" and has Take it back. The chat list says "Waits until 12:10" or "Waits for sign in". The words are in
  `shared/fixtures/account-line.json`
- At that time, or within a minute when there is room earlier or you signed in, the chat reads the live usage, goes on with
  your message and says "Went on at 12:10". Still full, the line takes the new time. The wait survives a restart, and Stop ends it
- Go on, and another account in the Account menu, ask first, because everything in the chat goes there. It counts for that chat
  only. The line then has Go back to Work, and says when Work is back. Its x closes it for this chat in both apps, until
  Work is back or there is something new to say. When going back fails it says why, with Retry. When the
  other account does not start, the chat says so, stays where it was, and your message waits again
- A new chat says the same before you send, and its page asks again every minute while it is open
- Summaries, names and commit messages wait for the account too, and never use the other one
- Without a Work account ever set up, everything runs on Personal. The third account is picked by hand only. Codex has no
  other account, so its chats only wait
- A question to Mordin is the exception: it starts on the other account when its own has no room, without the
  connectors of that account, and a line under the answer says so. With both full it waits for
  the earliest reset and starts on the account that has room then. Once it has started, the chat waits for its account like any other

The phone's Chat settings show the account (Account 1 to 3 unless `accountLabels` in `~/.mekk/settings.json` names them) and switch it by hand, as does Account in the desktop's model menu; a chat that is working has to stop first. A switch restarts the Claude process, so Claude recreates the chat's scheduled jobs in the new one.
Only the CLI's own usage-limit notice (session, weekly or model, with a time or a date) or the SDK's refused rate limit event counts as a limit, so a reply that mentions a rate limit does not make a chat wait. Mordin runs mark the account from the same event.
Before a new chat starts, a limit mark is checked against the account's live usage, at most every 5 minutes and
without sending a prompt. The mark is cleared when the 5-hour and weekly windows are under 100% and no per-model
weekly window is full; a failed check keeps it.

## Usage

Usage shows one logged-in account at a time (Personal, Work and Enterprise for Claude, and Codex), by display name only; organization names and ids are never read or shown. It has a bar for each limit (Next 5 hours, This week, the week of a model, or the monthly credits of an account with only extra usage) with what is left and when it starts again, such as "Starts again on Monday 09:00". A limit that will run out before that is red and says when, such as "At this pace full at 18:40": its use so far goes on at the same rate, and the first tenth of a window says nothing yet (`full_at` in `ops/usage.rs`, `fullAt` in `ops/UsageLogic.kt`). Under them "Last 7 days" shows each day's highest 5-hour and weekly percent, and Tokens each day a bar for each of the last 7 or 30 days with the total of each kind; pointing at a day shows its number. On the desktop Usage is a group of Settings, on the phone a page of the menu where the tokens are a page of their own and a tap on a day shows its number. The numbers are in `shared/fixtures/usage.json` (`desktop/app/src/ops/usage_page.rs`, Android `ops/UsageUi.kt`). The phone remembers the picked account and leaves out a limit that is off; the desktop does neither. A failed load says so with Retry.

The data comes from `GET /api/usage?days=30` (days 1 to 366), built by `usageReport` from the store `~/.mekk/usage.db` (`server/src/usage/`). The server fills it three ways: every 5 minutes, and once at start, it reads each logged-in account's live usage without a prompt and saves one sample (each window's percent and reset time, extra usage, and the raw answer), skipping an account whose read fails; every assistant message in a Claude chat or subagent stores its tokens, model, chat and account, keyed by the API message id so repeats are stored once (OpenRouter and Codex chats are not stored), and each call to the ask endpoint stores its tokens the same way under the account it ran on, with chat `ask:<caller>`, so asks count in that account's token totals; and on the first start a background job reads every transcript under `~/.claude/projects` once, one file at a time, taking the account from `chat-accounts.json` or, for an unknown chat, from its folder's profile (marked as guessed). Old samples are not pruned.
