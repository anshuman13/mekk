# Layout

There are two clients: the desktop app (GPUI, `desktop/`) and the phone app (Android, `android/`). They share the
server, Mordin and the rules in `shared/fixtures`. A feature only one of them has says so.

## Desktop

The strip along the top has the tabs, the sidebar stands at the left, and the page is a panel with a margin around it. Under it a
footer has the way to the chat, and Mordin's pages have his box in the page instead. The parts, their places and their sizes follow Linear.

- **Top strip** (`shell/titlebar.rs`): the sidebar toggle, the places used last, Back, Forward, the tabs and a plus. A tab
  (`shell/tabs.rs`) has a page or a session, with its own Back and Forward. A right-click has Pin, Duplicate, Reopen, Close,
  Close others and Close after. A pinned one stands first as an icon and stays when others close
- **Sidebar** (244px, `sidebar/`; drag its edge for 200 to 420px, which stays after a restart): Mekk with its menu (Settings, Usage), search and New session. Then Needs you, Pull requests
  and All sessions, the section **Mordin** (Home, Tasks, Meetings, Slack, Projects, and under More the Board, the Library, Routines, Memory, Finance
  and Travel) and the section **Sessions**. At the foot are the app's update, when there is one, and Help, which opens the palette. Up and Down move
  over the rows, Enter opens. The name of the Mac in use also stands at the foot, with the others in its menu, when there is more than one. A Mac that answers
  has a green icon there.
  Both sections fold and stay so after a restart. ⌘B closes the sidebar
- **Sessions** by project (`groups` in `sidebar/projects.rs`): pinned ones first, then stopped ones, then the newest. A sign at the right says
  that one works, asks or failed. Under them are Files, Changes with the number of changed files, Sketches and Going live of that project; in a project
  other than the open session's they open its last session first. The builds a chat started fold under it. What you asked Mordin is not
  here but on All sessions, under Mordin
- **Projects** are repos: the chats of a repo's worktrees stand under it (`sidebar/folders.rs`). Pointing at a project shows a plus for a new
  session in it and ···, which a right-click opens too: all its sessions, the folder with its branch and "2 uncommitted", and each worktree
  with that or "Merged". A click on one starts a session there
- **Footer** (`shell/dock.rs`), not on Mordin's pages: Chat, and a history of the last ten sessions by day.
  The button opens the chat over the page as a panel, up to 457 by 686px, which it covers instead of making it narrower. Its header opens it as a
  page or closes it. On Mordin's pages stands [his box](hub.md#mordins-conversation-on-the-desktop). ⌘F, Page Up, Page Down, End and the answer keys go to the
  chat while it has the keys, else to the page
- **Session page** (`shell/rail.rs`): the header has the project and the session's name. At the right, with 900px or more, stand cards for its
  properties (what it does, its folder and its branch, named without a leading `chat/` and the number at its end), its changes and its
  terminal. Each folds, and the button over them hides them all
- **Review** (`shell/dock.rs`, `workspace/files/review.rs`): the session at the right of its files, under the session's header. A file or commit under Changes, See all there
  and a file card in the session open it ([editor.md](editor.md#review)). It stays in the tab of the session
- **A page's own list** (Files, Changes, Pull requests) stands at its left. That of Files can be hidden and made wider ([editor.md](editor.md))
- **Row menu** (the ··· button that takes the sign's place while you point at a chat in Sessions, or a right-click,
  `sidebar/row_menu.rs`): Rename, Pin, Mute and Archive, the same words in the same order as on the phone
  (`shared/fixtures/chat-menu.json`). Rename asks over the window. Archive happens at once and shows Undo for 8 seconds, which puts the chat back in its place.
  It is greyed out for a chat that runs or waits on you, or that started one that does, also when a search hides that one (`at_rest` in
  `sidebar/projects.rs`). It takes the builds a chat started with it; on such a build it takes only that one. A pin and a crossed out bell stand in place of the age
- **Editor, Source Control and GitHub**: see [Editor](editor.md) and [Workspace](workspace.md)
- **Terminal** (⌘J): a page with the terminals of the open session, one pill for each, New and Close. ⌘J again goes back to
  the page before
- **Command menu** (⌘K, ⇧⌘P or F1, `palette/`), over any page. Empty, it has the sessions that need you or work, then what you can
  start (New), where you can go and what you can show, each with its keys. A text finds commands first, then open and saved
  sessions, open tasks, meetings, Library pages and routines by title, at most 4 of a kind and 12 rows. When nothing fits it offers to ask
  Mordin or to start a session with the words, which are put in the box and not sent. "Add task: ..." adds the text as a task and stays on the page,
  which says "Added" with Undo; the date, repeat, tags and estimate it read stand at its right. The last row, Show all results, takes the
  text to the [Search page](hub.md#search), the only one that asks Mordin for transcripts. While Mordin does not answer a row says so and tries
  again. Text in files has its own search (⇧⌘F)

### Menus and dialogs

A menu has its keys at the right and its destructive entry last, in red under a line (`kit::menu_item` is an entry with a
key). A dialog (`theme::dialog`) has a question as its title, one sentence,
Cancel and one filled button named for the act. Enter answers it, but not when it deletes: there Tab goes to the button
first. Escape or a click beside it cancels, and the focus returns to where it was. Delete in the Explorer, Undo All and
Stage All & Commit ask this way. Delete for good has Cancel as its filled button and Delete for good in a red outline (`for_good`). A chat is archived at once, with Undo.

### Back and Forward

⌘[ and ⌘], a mouse's back and forward buttons, a two-finger swipe (fingers to the right go back), the Go menu and the
command palette step through the last 50 places the tab showed. A place is a page with its open item: a chat, a
meeting, a task sheet, a stock, a pull request, a file and its line. Typing in a search, sorting, folding and scrolling
are no steps. A step puts the scroll back too, a new place drops what was ahead, and a place that is gone, such as a
deleted task or a closed chat, is skipped. Links such as "← Meetings" still go to the page they name, and Escape closes
what is open.

A swipe counts from 80 px, when a round arrow shows at the window's edge, and acts when the fingers lift. What scrolls
sideways under the pointer (the board, the week, editor tabs, a wide table, a long line) keeps the swipe unless it is
already at that end. The Sketches preview is a web view and gets its own swipes.

In code: `desktop/app/src/shell/history.rs` holds the trail, `swipe.rs` the gesture and `steps.rs` ties them to the pages.
A page has `place`, which names its open item and scroll position, and `go_to`, which shows them again or answers false.
Something new that scrolls sideways goes through `kit::sideways`.

On the way back to Home, the meetings list and Search, the row you opened is marked again, so the arrows go on from it.

## Phone

- **Two parts** (`app/nav/`, `Tabs.kt`): Mordin and Code, with a switch at the bottom of a phone and a rail from 600dp. The app opens in
  Mordin. Each part has its name, the menu and the search over its tabs: Today, Tasks, Meetings, Board and Projects, or Sessions, Pull
  requests and All projects. A tap on the other part goes to the tab you left it on, and one on the part or the tab that shows goes to its top.
  Code has a dot while a session needs you (`waiting` in `CountsLogic.kt`). What a tab can do is behind the dots beside the search
- What opens over a tab has Back in place of the menu, and neither the tabs nor the switch: a session, a task, a folder, the pages of the
  menu, and All chats (`barShown` in `BottomBarLogic.kt`, `NoParts`)
- **The box** (`chat/composer/Box.kt`) has the same place and shape everywhere: "Ask Mordin" on his tabs, "New session" on those of Code,
  "New session in shop" in a folder and "Reply to this session" in a session. A tap on the words opens it with the keyboard and one
  on the mic listens. Words you did not send stay in it. + adds a photo or a file, and in Mordin's box Talk, where he answers aloud
- **Today** (`codex/today/`): Mordin says what matters now, with the rest and the tasks of today behind a line each ([Home](hub.md#home)). A
  pull request opens in Pull requests
- **Mordin's conversation** opens from his box ([Thread](hub.md#thread)). A notification of his opens it too
- **A new session** is written in the box over the page you are on, with its folder and its model on top
  ([New session](chats.md#new-chat-going-on-and-going-back))
- **All projects** (`folders/`): every project, the one used last first, with how many files are changed. A folder has its Sessions, Files and
  Changes. The last two read through a session, so the last one of the folder is opened first
- **Search** (`codex/search/`): one page for sessions, tasks, meetings, the Library, routines and files. Files are found by name in every
  project with a session, 20 at most, and each says its project; the server keeps the lists of names for 5 minutes after the last
  search (`workspace/projectFiles.ts`). A worktree counts as its project, but for the open session its own folder is searched. Before you
  type it has the sessions used last. The filters are behind the icon in the field, and X closes it
- **Back** (`History.kt`) goes to the screen you came from, with the button and the gesture alike, after it closed what is
  open on the page. The whole app has one history, and each screen is in it once: opening it again moves it to the end. A
  link or a notification returns to the screen it was opened over. When it started the app, a chat goes to Sessions, a
  meeting to Meetings and a task of the Board to the Board, then to Today. The swipe on the title and the arrows between builds or agents return to where you
  were before the first of them. A chat, meeting, Library page or routine that is gone is passed over. A half-typed
  message stays, and the way back is kept when Android stops the app
- **Menu** (`app/menu/`): the button at the top left of a tab opens it over the whole app. On top is the Mac in use, and a tap on it lists the others
  (`MacSheet`); one you pick shows its sessions. Under Mordin are Slack, Library, Routines, Memory, Finance and Travel, under Code Terminal, Sketches and
  Going live, and under This Mac [Status](hub.md#mordin), Usage and Settings. Back closes the menu first, and Back from a page opened from it
  returns to the page under it. A link that opens a page closes the menu. While a server restart waits, the button has a dot and Settings says "Server
  restart waiting". MCP servers open from Settings and from a session's Connectors
- **The box of a session**: empty and without the keyboard it is one row: +, the text and the mic, with Stop while running. While you type the text has the full
  width and grows to 6 lines, with +, the mic and Send (or Stop) under it; without the keyboard a draft shows 2 lines
- **The + menu** (`AddMenu.kt`) opens over the box and leaves the keyboard open: Camera, Photos, Files, Talk, Ask on the
  side, Connectors and Permission with its current value, which is picked in the menu or under More at its end. Connectors lists the chat's MCP
  servers with a switch that turns one off for this chat, and Manage opens the MCP page.
  Photos and Files take several in one go (`Attach.kt`); they upload one at a time in the order you picked them, and more can be
  added meanwhile. Each is a row over the text (`FileList.kt`, chats.md), and an upload goes on when you leave the chat
- **Dictation** (`ComposerDictation.kt`): the mic turns the row under the text into Cancel, a level line, Stop and Send. The
  words appear in the text while you speak, and it listens through pauses until Stop or Send, a minute without a word or
  10 minutes. Cancel takes out only what was dictated, not what you typed meanwhile. Talk in the + menu is the same
  without Stop: Send ends it and marks the prompt as spoken
- **Chat settings**, from the chat's menu or the ring in the header: the name (a tap renames), Context with its ring, the
  plan's usage when it runs high, More (the permission and how it writes), model, effort, account, transcript view, Add folder,
  Run for a coding job, Tools and Close chat, which stops the agent and keeps the chat in Sessions.
  Add folder (Claude and Codex chats) shows the project list of a new chat and lets the agent use a second folder,
  kept per session in `~/.mekk/added-dirs.json`; each shows as a chip above the field with a close mark
- **Page header**: every page has one header row: Back, the title and at most two icons. A line under
  the title shows only where a date matters, as on a trip or a pull request
- **Pull to refresh** syncs Home, Tasks, Meetings, the Library and Routines
- **Scroll restore**: Back from a task or meeting returns the list to its place, per list and profile filter
- **Row swipes**: a swipe acts when released at least 80 dp from where it started; a task's left swipe past 55% of the
  row deletes instead of snoozing. Every swipe that completes, snoozes, moves, deletes, pins or archives shows one snack
  with Undo for 5 s; a newer swipe replaces it
- **Haptics**: a swipe action, a completed task, a long press, a pull refresh and a drop give a short tap
- **Touch targets** are at least 48 dp high
- **Offline**: see [When a Mac does not answer](#when-a-mac-does-not-answer). The interval sync runs only while the app is
  visible
- **Share to the app**: text or a link shared into Mekk asks "Add as task" (with a time read from the text), "Send
  to chat", or, when a meeting runs or starts within 15 minutes, "Add to meeting notes". Shared files are copied to the phone at once.
  One that cannot be read or is over 100 MB is named with Leave it out, and nothing goes before that. The words and
  the files wait together until the Mac has them: the line at the top says it when the Mac does not answer, Undo (or Remove in the chat) brings them back to
  the page, and they go in order, also while the app is closed or after the phone was restarted (`app/share/`)
- **Phone alarm**: `mcp__mekk__phone_alarm` (time HH:MM, optional day within the next 7 days and label; no
  approval) sets an alarm in the phone's clock app. The server sends it to the native app stream (`client=phone`, not
  read-only) that opened last; with none it answers "No phone connected". In the background the app posts a "Set alarm
  07:30" notification and sets it on the tap. A read-only app does nothing, so the call ends after 20 s

Installing and updating the phone app is in [macs.md](../macs.md#native-android-app).

## Chat lists

The rules both clients or the server apply:

- **States**: Needs you (question mark), Working (open ring), Stopped (cross, the last turn errored, cleared when the next starts)
  and New reply (dot, a turn ended since you last had the chat on screen). A quiet chat has no sign
- **Seen** is kept on the server, per row, so a chat split by /clear or run by a build has one mark. `seen.json` in
  `~/.mekk` holds when you last opened the chat (0 is marked as unread) and `turn-ends.json` when its last turn ended
  and whether it failed. Your first message in a chat makes its entry; a chat with no entry, such as a scheduled job
  you never opened, is never unseen. The server works out `unseen` for open and saved chats and sends a `seen` message
  to every client when a mark changes (`server/src/host/seen.ts`). An open chat's own fields win over the saved ones.
  A chat is seen when its transcript is on screen. The phone reports the chat it shows while the app is in front,
  when it comes on screen and when a turn ends there (`app/hub/HubSeen.kt`). The desktop app reports it in the front
  window: when the chat opens, when you come back to it with a mark on it, and when a turn ends while you watch
  (`desktop/app/src/store/seen.rs`)
- **What needs you**, in order: needs you (longest wait first), what you put off ("Later, 14:00" with Answer now, the soonest
  first, no state mark, and not on Home or the widget; see Later in [chats.md](chats.md)), failed and unseen, finished and unseen (newest first),
  running (by title). A chat whose plan waits for Build all needs you with "Build plan". A failed chat you have seen keeps its label but leaves the list. The rule is `needsYou` in
  `shared/chat/needsYou.ts`, with its cases in `shared/fixtures/needs-you.json`. The phone's thread, Chats sheet and row states
  run it (`sessions/NeedsYou.kt`), the desktop runs it in `desktop/app/src/sidebar/rules.rs`,
  for Sessions and for the chats that wait on Home (`desktop/app/src/needs/`)
- **Title**: your own name for the chat, else its first prompt. A first prompt that starts with @mentions is titled by
  its next text, then "About store.ts" for a file or "Follow-up chat" for a chat, at most 80 characters
- **Order** of the open chats in the Mac's palette is taken once and kept: a chat that changes state keeps its place and a
  new one goes first once (`shared/fixtures/session-order.json`)
- **Archive** takes a chat out of the lists for 7 days (`server/src/agent/claude/sessions/bin.ts`). After that it is
  [deleted for good](delete.md)
- **Archive is the same for Claude, Codex and OpenRouter chats** (`agent/archive.ts`): it only adds an entry to `~/.mekk/bin.json`, and
  every list leaves out what is in there. Undo and Restore take the entry out. Codex's own archive is not used.
- **An archived chat can be read.** It opens without its agent, a message to it is refused, and an open one stands in no list
  (`archived` on the session and the live chat, `until` is the day it goes). The search finds archived chats too and marks them.
  Restore stands where the box would be, with the day the chat is deleted for good if it has one (`chat/archived.rs`, phone
  `chat/old/ArchivedChat.kt`). A restore that fails says why, with Retry
  A packed one gets its messages back beside Claude's other chats when it opens. Its packed copy goes only once it is restored, so a
  restore that fails leaves it as it was and says why (`packed.ts`)
- **Auto-archive**: once an hour the server archives every chat idle for 7 days (`ARCHIVE_MS`), except pinned chats, Codex threads that Mekk never ran,
  open chats that run or wait on you, and the latest row of each folder (`autoArchive.ts`). A chat you restore counts its week
  from that day (`~/.mekk/restored.json`), and stands in the lists as used then, so first in its project.
  Undo right after Archive (`undo=1`) puts it back in its place instead
- **Worktrees**: archiving a chat removes [its own worktree](chats.md#a-worktree-per-chat) and the ones its helper subagents ran in, changes and all, but one with a changed `.env` stays; a helper's
  branch goes too unless it has commits the checkout lacks
- **Pins and mutes** are kept in `~/.mekk/pins.json` and `mutes.json`, and a change goes to every device at once (the `pins`
  message). A binned chat keeps both until it is deleted for good
- **Muted**: a muted chat sends no notification or push, also from the chats it went on in after /clear (`isMuted` in
  `mutes.ts`, asked by `integrations/notify.ts`). It still shows in Needs you
- **Folder missing**: a chat whose folder is gone stays listed. `/api/sessions` marks it `missing`, and the server opens
  it read-only: a prompt gets a system line instead of being sent
- **Code folder**: the code folder follows the agent across worktrees. When it edits a file in a linked worktree inside
  the workspace folders or `~/.paseo/worktrees`, the chat's `workDir` becomes that worktree; an edit in the chat's own
  folder brings it back (`server/src/workspace/codeDir.ts`)

On the phone:

- **Sessions** has a button for each project, a filter with the status and the grouping, and the last sessions of each project
  under its name: those that need you first, then pinned ones, then the last used, five at most. A project that rested for
  two days shows only pinned and failed ones, except the two used last. All in <project> and All sessions open
  [All sessions](#all-sessions), which has the same buttons and filter (`listGroups` in `ChatList.kt`, `ListLook.kt`). A tap opens a session, one that needs you at its question
- A row is its sign, its title, and its project and age at the end. The sign is the chat's own or that of a build it started, whichever
  asks most of you, and a speech bubble when it is quiet. One you put off has "Later, 14:00" under it and Answer now
- Without the Mac the page has the chats it had, or else those saved on this phone. A failed load says so with Retry, under the open chats if there are any
- A long press opens a sheet with Rename, Pin, Mute and Archive, as on the Mac (`sessions/ChatAct.kt`, cases in `shared/fixtures/chat-menu.json`).
  Archive happens at once and a line at the bottom offers Undo; it is off for a chat that works or waits for you. A row swipes right to pin and
  left to archive. A running or waiting chat only swipes right, and nothing swipes or opens in read-only mode
- An open chat that failed ends with "<Provider> stopped: <the error's first line>" and Retry; a stalled one has Resume above
  the composer, which stops the hung turn and sends "continue" once

### All sessions

One page in both apps with every open, closed and archived chat (`desktop/app/src/sidebar/all/`, phone `sessions/all/`; rules and
texts in `shared/fixtures/all-chats.json`).

- **Projects**: a button for each, the last used first. A press shows only its sessions, a second press all of them again. On the
  Mac the folder in a session's header and All sessions in a project's menu open the page with that project
- **Filter**: one button with the status and the grouping, by project (from the start) or by day. A chosen status shows as a
  button with a cross. The status is All, Needs you, Working, Failed or Archived. All leaves the archived chats out until you search
- **Groups**: by project, the last used first; one with more than 20 shows those first and Show N more. By day: Today, Last 7 days, this month, the earlier months of this year, then each year. Today, the last 7 days and the
  newest group are open, and the older ones are closed
- **Search** takes the place of the header and finds sessions with every word in their name, and from 3 letters also those where it was said, archived ones too
  (`GET /api/sessions/search`). The chats found stand in one list, the last used first, with the line that was found.
  On the phone that line starts just before the words.
  A click opens the chat at that line, which stands out for 3 seconds (`transcript/found.rs`, phone `chat/old/`). Older messages load until it is there. On the Mac a line from before a `/clear` can't be shown,
  and it says to open the chat on the phone
  It stays inside the filter
- **Square ticks** pick one or several chats: on the Mac when you point at a row, on the phone with the tick in the header or
  a long press. A chat that works or waits for you has none. Archive and Delete for good work on what you picked, and Restore when all of
  it is archived. Under Archived the filter's menu has Delete all archived
- **Both deletes ask once** and name the chats with work that is not merged. One that fails says why at the foot, with Retry

## Chat transcript

Opening a chat sends its last 150 events; older ones are paged in on demand, 150 at a time, with the scroll held on the
same row. The steps of helpers show no row: a load goes on past them until it has 20 events of the chat itself, and they do
not count when an open chat drops its oldest events. The desktop app and the phone load them when you scroll to the top. The phone also loads up to 3 pages by
itself when a chat opens with fewer than 3 replies, keeps a "Show earlier (N hidden)" row to tap after a page failed, and
folds a prompt of more than 6 lines behind Show more.

## Specs

- **Spec tasks**: a Markdown file under `.mekk/specs/`, `.claude/specs/` or `.kiro/specs/` with `- [ ]` or `- [x]`
  lines gets a Tasks header with "N of M done" in the desktop editor and the phone's file view. The phone lists the open
  tasks, and a tap on one shows it whole with Start. Start sends that task to the chat with the rule to mark it in progress and tick it when done, queued while the agent runs. The parser is
  `shared/build/specTasks.ts` with `shared/fixtures/spec-tasks.json`, mirrored in `workspace/FilesLogic.kt` and
  `workspace/editor/spec.rs`
- **A spec from a request**: `/build <request>` writes a plan, from which the spec is made, and waits for Build all ([Runs](runs.md))
- `/spec-review <path>` has the agent start two subagents that see only the spec: one lists what it had to guess, one
  checks the paths, names and commands it names against the repo

## Links

The server serves no web app: `/` and unknown paths answer 404. A link with `?chat=<id>` from localhost or a NetBird
host, as in notification clicks, opens that chat in the desktop app (`desktop/app/src/shell/link.rs`), and with
`&page=deploy` Going live in its project; any other link
only raises the window.

## Going live, Pull requests and MCP servers

**Going live** (only with `deployUrl` set in `~/.mekk/settings.json`) says which changes of main customers do not have yet:
"3 changes are not out", what customers have, the newest changes by title, and at the side the places with what runs there and how the
checks went. It is about the
first production place that main is not out on. `default_branch_only: true` in the deploy file marks production; of several
marked places those named production. Without any mark it is the place named `prod`, `production` or `live`. A project without
one shows only its places. With several apps in the project each has a tab.

- Deploy to production asks once, with the number of changes and the state of the checks. It reads GitHub again first: when
  main has a change that is not in the list, nothing is asked and the new list shows
- With failed checks Ask for a fix is the button. It opens a new chat in a folder of its own at main's newest commit, with the
  logs of up to three failed checks in the box, not sent. While checks run there is no button. In both cases the menu has
  Deploy anyway, where Cancel is the filled button
- With everything out, or a deploy on its way, there is no button
- When the newest deploy failed, the page says at which step, shows the last lines of the service and what customers still have.
  Fix with the agent sends the step, the reason and the lines to the open chat, and Deploy again asks the same question as before.
  Open the whole log leads to the service. After many failures Mekk reads back until it finds the version that runs
- While it goes out the page shows its steps, read every 10 seconds. The steps to come are those of the last deploy that
  worked there. A deploy without a word for an hour is no longer shown as running
- You are told how each deploy you started in Mekk ended, also after a restart; a press opens Going live
- When GitHub does not answer, the last state shows with its time and nothing can be sent
- Without a deploy file, Let the agent write it asks the open chat for one. A file with a mistake shows the line, and until
  Fix with the agent has repaired it the server lets nothing out

Both apps show the same step of a deploy, whichever started it.

Each place opens its own page: what runs there, since when and by whom, and the versions that ran there. Only the one
before has Put back. The question lists the changes that leave, and Cancel is its filled button. Afterwards the page lists the same changes as
taken back, with Send them again, which asks once more, and Find the cause, which asks the open chat. When it fails, a line says
that nothing was put back, and its Retry shows the question again. A version that was taken back is never offered, and the question says so. A place that takes branches
lists those you changed last, then those of others, and main; the search looks at all branches on GitHub and takes a pasted
commit. Production, and an environment with `default_branch_only`, takes only main.

The server reads main and the branches from GitHub, so the chat's folder and its branch do not matter, and it writes the words
of both apps (`server/src/integrations/deploy/page.ts`). `POST /api/deploy/run` needs the commit and the state of the checks
that the question showed. It sends nothing when either changed, or when another deploy to that place is on its way. What it
follows is in `~/.mekk/deploys.json` (`deploy/follow.ts`).

**Pull requests** is one list for the projects of all open sessions and of those you used in the last 30 days (`GET /api/gh/pulls`, `server/src/integrations/pulls/all.ts`).
It is read when the app starts, each hour and when the page opens, so the sidebar has its number from the start. GitHub is asked again after 5 minutes for a project with an open session and after an hour for the rest, or when you change something here. The server says where each one stands, so both apps show the same groups. Under Needs you: Needs your review, Stopped (your own
with conflicts, failed checks or a request for changes, with the reason in red) and Ready to merge. Under Waiting: Waiting for others,
Between others, and Done with your own that were merged or closed last, folded. The filter leaves out projects, and the plus opens the
form of a new pull request for the open session's branch. Without GitHub the page says so with Try again, and a `gh` setup error
has its fix there. The routes of one pull request take `dir`, a folder of its project, in place of a chat.

On the Mac (`desktop/app/src/ops/pulls/`: `mod.rs`, `list.rs`, `page.rs`, `overview.rs`, `side.rs`, `diff.rs`, `review.rs`,
`merge.rs`, `found.rs`, `edit.rs`, and `one.rs` for what is kept and written) a pull request has two tabs, and at their right
the button for the next step and the session that made it:

- **Overview** has the text, what happened, and what everybody wrote: reviews, threads with the solved ones behind one line, your
  comments that wait and what the agent found. A comment at the foot and an answer in a thread go to GitHub at once
- **At the side** are the state, the reviewers with Ask for a review, the checks, the branch and the files. A check has a menu with
  its log, Fix in a session and Run again
- **Diff** (`desktop/app/src/diff/cards.rs`) has all files under each other. The lines a patch leaves out are read from GitHub
  when you open them. The bar goes to a file, shows one commit alone, and has Side by side and Hide changes in spaces. A press on
  the plus at a line opens a comment there, which waits under it for your review; Ask the agent puts the line in the box of the
  open session, not sent
- **Reviewed** is set once the end of a file was on screen, or by its tick. A file too long to show says at its end how many lines you
  see, and never counts. Files can be folded, hidden and filtered by language ([workspace.md](workspace.md)). One that is folded or hidden is not
  read by that, so Approve still asks. A comment or the list of files opens it again
- **Review** opens your review with a text and Approve, Ask for changes or Only comment, on my own only the last. Approve asks first
  when a file is not read. What does not get through stays with Retry
- **New commits** are looked for every 30 seconds. The page stays as it is until you press Read the new changes, and nothing goes out
  before that
- **What stands in the way** is one line on the Overview: failed checks with the log and Fix in a session, or conflicts with
  Solve in a session and Solve it yourself, which begins the merge in the branch's folder and shows it on Changes. The new
  session has the prompt in its box, not sent. While it works the line leads to it
- **Merge** is the button of your own, or of one you approved, with the way to merge in its arrow. While something is in
  the way there is the switch **Merge when ready** in its place. It is GitHub's auto-merge for the commit you read (`own.ts`). GitHub takes it
  only when the project allows it and requires a check or a review, else the page says why
- **The menu** has Copy link, Open on GitHub, Edit title and text, Open the branch in a new session, Ask the agent to review,
  Approve without reading, Merge anyway and Close pull request, which asks first

Open the branch in a new session puts it in a new worktree (`server/src/integrations/pullFolder.ts`) with a
chat that offers to start the project. No other folder changes its branch.

Every review and Merge send the commit you read (`sha`), and the server refuses them when there is a newer one. The files
that changed with it come first then. They are also refused until you went on with the newer commits (`seen`), and an
open question stays about the commit that showed when it opened.

On the phone (`ops/pulls/`: `PullsUi.kt` the list, `PullPage.kt`, `PullParts.kt`, `PullRead.kt`, `PullReview.kt`, and
`PullReading.kt` for what is kept and written) the list is a tab of Code with the groups of the Mac and Done at its end.
A tap opens a session of that project behind the page, which reads through it (`AllPulls.kt`). The page is the one of the Mac, with
these differences:

- One page has the text, the files, the comments and what happened. A press on the line of chips under the title opens a
  sheet with the state, the reviewers with Ask for a review, the checks and the branch
- The next step stands at the foot: Read the changes, Next file, Finish the review, Merge, Fix in a session, Solve in a session,
  and Next pull request after a merge
- A file is a page of its own. A press on a line opens a sheet with Write a comment and Ask the agent. A swipe left or a long
  press on a file in the list marks it as read or not read
- Merge when checks pass stands in the menu, with How to merge, Merge anyway and Close pull request
- Back goes from a file or Your review to the page

The server (`server/src/integrations/pulls/`) keeps your review and writes the words of the page for both apps (`words.ts`).
`GET /api/gh/pr/:n` has the pull request with its `threads` (the comments on lines) and `review`, and each write answers with
the new `review`:

- `POST /api/gh/pr/:n/mark` (`path`, `hash`, `as` `opened`, `read` or `unread`), `seen` (the commit you go on with), `text`,
  `comment` (the same `id` changes it), `uncomment` and `asked` (this chat reads it) change one thing in the review kept in
  `~/.mekk/pull-reviews.json` (`draft.ts`). `sha` is the commit the page shows
- `send` (`event` `approve`, `request_changes` or `comment`, `sha`, `text`) posts one review with its comments and then the
  replies (`send.ts`). When it does not get through, `failed` says why and all that did not go out stays. Before a second
  try it looks on GitHub for the first
- `edit`, `close`, `ask-for`, `say`, `reply`, `rerun` and `auto` go to GitHub at once (`own.ts`), and `solve` gives a session for the conflicts.
  `GET .../file` and `.../commit` have the text of a file and the patch of one commit
- `GET /api/gh/pr/:n/head` has only the newest commit and when your review changed last (`changed`), for a page that is
  open. It reads again when either is newer, so what you do on the phone shows on the Mac
- `fix` has the prompt for a failed check (`name`, `url`), or without one for all that failed, with what reviewers ask for
- A change over 20,000 lines or 300 files is read with git, as GitHub's command gives nothing. The first 40,000 lines or
  2 MB are in `diff`, and a file that is cut has `lines` and `shown` (`patch.ts`)

A press on the notification that somebody asks for your review opens the pull request (`?chat=<id>&page=pull&pr=<n>`).

Merge asks once. The question has the checks, who approved, where it goes and that the branch is removed (`mergeOf` in `pulls/words.ts`). With a check that
failed or runs, a draft or somebody who asks for changes, Merge anyway is in the menu and Cancel is the main button of its question. How to merge
is kept for each project (`~/.mekk/merge-ways.json`). A branch that other open pull requests go into, or one of a fork, stays. When GitHub refuses, its reason stands on
the page, with Ask somebody when an approval is missing. After a merge the page says where it went, and that the folder of the
branch goes by itself when Mekk made it and nothing in it is uncommitted.

After Merge the page says where the change is now and that its branch is gone, with See what can go live, when it can, and
Next pull request.

**MCP servers** is a page of Settings (`ops/mcp/`, on the phone `ops/McpUi.kt`). It lists the servers in two groups: Needs attention (a
sign-in or a failure; Needs you on the phone) and Working, on the desktop seven until Show more. Servers that are turned off stand
behind one line under them, on the phone in a group of their own. The search and the filter for Show (all, connected, not
connected, hidden) and Source show all they find (`shared/fixtures/mcp-groups.json`). Both apps go by one rule: a server that is signed out or does not
start needs you. One you have not approved in Claude Code says Not approved, one Mekk can't check says Not for Mekk, and neither is red or first (`blocked`).
The menu of the list has Check all, Show hidden servers and Add claude.ai connector, on the phone also the search, the filter and Add a server.

- A row has the name without the `claude.ai ` prefix and, under it, where the server comes from or why it does
  not work. One that needs attention has the button that helps: Sign in, Retry, or Details. "OAuth via Claude" is a server
  Claude signs in to itself
- A server's page has who is signed in, where it comes from, who uses it and its tools; a press on a tool shows what it takes. Its menu has
  Move to Work or Personal, Manage on claude.ai (which opens in the browser), Off in this session, Turn off (only for an app of ChatGPT, for every
  session) and Hide or Show it again. On the desktop a right-click on a row has the same menu
- One that does not start shows what it says, with Retry and Fix with an agent, which asks the open session to look for the cause and
  to ask before it changes anything
- Hide and Move go by the whole name, and Hide has Undo. What was hidden or moved by the first word of a name before stays so (`shared/fixtures/mcp-hidden.json`)
- Sign in on the phone opens claude.ai there for a claude.ai connector and names the account to use. Any other sign-in ends on the Mac,
  so the phone asks "Are you at Studio?" before it opens. The page goes on by itself when you are done.
  When the connection starts to work in another account instead, the page names both and offers Sign in again
- Add a server sends the open session a prompt: it asks what to add, adds it after your yes and checks that it works
- No client can run a tool from a form

## Changes on the phone

Changes is a tab of a folder (`workspace/ChangesUi.kt`, `workspace/changes/`). It lists the changed files with a tick for each
that goes in, and has one button at the foot for what comes next, with the words and rules of the Mac (`CommitLogic.kt`,
`shared/fixtures/commit-step.json`).

- **Files** (`ChangedFiles.kt`): the tick or a swipe right leaves a file out or puts it in, a press on the row opens its change,
  and a swipe left marks it as viewed. A long press has both, Attach as context, the copy items and Undo changes. The menu of the
  page leaves all out or puts all in. Viewed files are grey, kept per folder by path and blob, so a later edit clears the mark
  (`shared/fixtures/viewed.json`)
- **Commit 3 files** opens the message over the keyboard (`MessageBox.kt`). An empty field is written from what is ticked, and the
  sparkle writes it again. The button beside "3 files" picks Commit and push or Commit only, and the arrow does it. The draft
  and the ticks are kept per chat until the commit (`CommitDraft.kt`), also when you leave the page
- **One file** has its lines with the hidden ones counted, Undo, which asks first, and Next file, which marks this one as viewed.
  You can swipe between the files. A press on a line opens a sheet with Show to the session, which puts the line in its box,
  Leave this change out, after which the tick of the file is half, and Undo this change
- **A push** (`StepNote.kt`) runs on the server and is asked for each second while the page is on screen, so you can leave it. It
  shows the last line the checks printed and Stop. What can stop it is in [workspace.md](workspace.md#source-control). When a check
  fails, its last lines show with Push again and Fix in a session. Commits that are not pushed are listed with Push
- **After a push** the button leads on as on the Mac. Open a pull request opens a page (`PullForm.kt`) with the title and the text the
  server wrote from the session, and the reviewers. They are saved per chat until the pull request is open, and you are then on
  its page. When GitHub refuses, a box says why, with Sign in when that helps
- **Stopped on conflicts**: Solve it yourself asks "Which lines stay?" for one place at a time (`ClashPage.kt`), with your lines,
  theirs or both. Next works once you chose, Back leads to the place before, and Finish the merge writes the lines and makes the
  commit. The server keeps the choices, so the Mac shows them too. A file that one side removed is chosen whole. Solve in the
  session gives it to the agent, and Stop the merge asks first. In a rebase only the session can solve it. A long press on
  a file has Mark as solved
- **The page's menu** has Commits, Get the newest, Change the last commit, Kept copies, Review the changes, Refresh and Undo all
  changes, which asks first. Change the last commit puts its message in the field, with Cancel over it. It is off for a pushed commit and for a merge.
  When your own changes are in the way of Get the newest, a dialog offers to set them aside and put them back.
  When they do not fit after it, a line says that they are in Kept copies, with Open
- **Commits** (`CommitsPage.kt`, `Commits.kt`) lists them by day, with those that are not pushed first and Push at the foot. The line
  under the title picks the branch or all branches. The search takes words, `author:`, `file:` and `sha:`. Compare with… in the menu shows
  what changed since another branch
- **One commit** (`OneCommit.kt`) has its message, number and time, and all its files with their changes under each other. The menu
  has Copy hash, Open on GitHub and Hide changes in spaces
- **Kept copies** (`KeptCopies.kt`, `CopyLogic.kt`) is in the page's menu, also in a folder without git. It lists what was undone in
  the project, what a pull set aside and what was stashed in a terminal. A tap opens a copy with its files, and a tap on a file
  opens its change with Bring back this file. For a file that has changed since, that page has Keep mine and Use the copy. The
  menu of a copy has Remove, which asks first. A line over the page says what came back, with Undo, or why nothing did, with
  Retry. Back goes one step: file, copy, list, Changes. In read-only mode nothing can be brought back or removed
- **After an undo** a line offers to bring the changes back for 10 seconds, from the copy the server kept ([workspace.md](workspace.md#source-control)).
  Without a copy nothing is undone, and a dialog says why with Retry (`app/hub/HubUndo.kt`).
  Undo of one change is refused when the file changed since the page read it; a line says so and the page shows the new text

A line under the message says when the commit also takes files staged outside the chat's folder (`also-commits.json`). A commit with a
mark of a conflict is refused in a dialog with the file and line, Go to line and Commit anyway (`conflict-marks.json`). The
text of a hook that refused it opens in a dialog.

The desktop page is in [workspace.md](workspace.md).

## Settings

**Desktop** (`desktop/app/src/settings/`): Settings takes over the sidebar with Back to app, which returns to the page it was opened
from, a search and the groups: General (Theme System, Light or Dark, Colours, code size, tab size, Tab inserts spaces, word wrap, and this Mac's
name, the [Design system](../design-system.md) and the version), Notifications, Accounts, Models, MCP servers, Usage and Macs. Each is one column in the
middle. The search (⌘F) finds a setting by its name or its group's, and a press on one or Enter opens its group. Up and
Down in the list open the group beside. The choices of this Mac are saved in `gpui-settings.json` in the app data folder.

**Phone** (`settings/`): one page where every row shows its value, in four cards. A row with a few choices opens
them in a menu in place.

- **Agents**: Accounts with how many are signed in, New sessions use, OpenRouter, On or Off, and MCP servers with how many need you
  ([models.md](models.md#personal-and-work-claude-accounts))
- **This phone**: Theme, Colours with the dot of each, Text and code, Notifications ([workspace.md](workspace.md)) and When Mekk is closed. Text and code has the
  transcript's Text size (on top of Android's font size), the Transcript view of sessions without their own, Code size and Wrap
  long lines. Transcript width is there only on a screen wide enough for two panes
- **When Mekk is closed** (`app/push/`) says On, Off, Setting up or Not set up, and its page has the switch, or what is
  wrong with ntfy and the button that helps. It needs the ntfy app with your own server as its default. Turning it on registers with ntfy, and the phone sends the address
  it gets to the Mac in use and to Mordin, again when it changed or did not arrive. Each time the app is opened it goes to
  every Mac that had it, since one can lose it (ntfy said it was gone, or the Mac was moved or restored). Off takes it away
  from every Mac that has it. The page says when ntfy uses another server, when a Mac has no ntfy server set or did not get
  the address, and, checked only while Settings is open, when the phone or a Mac cannot reach the server. A read-only app
  changes nothing
- **Connection**: Macs, with the one in use. Its page also has what Mordin last read there and the update of the app ([macs.md](../macs.md#macs))
- **About**: the version, and Count which features I use (off by default; turning it off asks first and deletes the counts).
  Counts are per feature per day, kept on the Mac for 90 days and never sent anywhere. Feature use, under it once something is
  counted or hidden, lists used and never used features for 7 or 30 days and hides or shows each. A hidden page leaves the
  menu and Tools. Older counts from the removed web app show as "web"

## Copy a file path

Copy path, Copy relative path (left out for a path outside the chat's folder) and Copy name follow
`shared/fixtures/copy-path.json`. The desktop app has Copy path and Copy path in the project in the row menus of Files,
and Copy path in Changes. On the phone a long press on a Files row or a file card opens them, and an open sketch's menu lists them.

Search in files uses `GET /api/search?q=` from 2 characters (`server/src/workspace/search.ts`): `git grep`, tracked and
untracked files without ignored ones, a plain folder search outside a repo, first 200 hits. The desktop Search page is in
[editor.md](editor.md); on the phone the box above the Files list shows hits as rows, and a tap opens the file at that
line.

## When a Mac does not answer

Both apps (`app/away/` on the phone, `shell/away/` on the Mac, words in `shared/fixtures/away-line.json`).

- **The line**: after 2 s without the Mac every page has one line at the top, "Studio does not answer. As it was at 08:10.",
  with Retry. The time is when the Mac last sent anything, kept across restarts. The page stays readable. On the Mac the
  line goes over the page and the chat beside it. An open session has it over its box instead, "Studio does not answer" with Try now, also on the phone
- **No network** (phone): "No network. As it was at 08:10.", without a button. It goes away by itself
- **Mordin's Mac**: when only that one does not answer, Mordin's pages alone have the line, with its name and the last sync
- **A page that could not load** says only that, and loads by itself when the Mac is back
- **What is wrong**: a press on the line opens a page with since when, what to check, the address, Retry and Use for the
  Mac you used last of those that answer. The phone also lists the messages that wait, each with Undo. The page closes when
  the Mac is back
- **Now on Laptop**: after a change of Mac, also by a link or a notification on the phone, one line names the Mac and what
  still waits for the first one. "Back to Studio" returns to the page and chat you came from. The line stays while messages
  wait, and otherwise goes when you open another page
- **The list of Macs** has every Mac you have used, the one in use first, with "Answers" or "Has not answered since 08:10".
  Remove from the list is in a row's … menu, and asks first when messages wait for that Mac (`mac-rows.json`)

What a chat does meanwhile is in [chats.md](chats.md).
