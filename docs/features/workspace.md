# Workspace and notifications

## Workspace

Repos come from the `roots` and `personalRoot` folders in `~/.mekk/settings.json` (default `~/workspace`). `AGENTVIEW_ROOTS` (colon-separated) overrides them.
Chats start only inside these folders or Paseo worktrees.

- Chats keep running in the background. Ones that need you are marked and listed first
- Failing CI on your pull request shows under Needs you
- A chat closes after 10 idle minutes with no one viewing it. Reopen it from Recent
- `GET /api/worktrees` says what each worktree still `holds`: files not committed, commits only on this Mac, commits on no branch, a changed
  `.env` or that it is in use. It can be removed only when it holds nothing, however long it was idle (`server/src/workspace/holds.ts`)
- A worktree shows Merged when its last commit is in a merged pull request and nothing is uncommitted. The branch name alone does not count

## Source Control

The desktop page Changes (`desktop/app/src/workspace/changes/`) has one box that says what comes next, the commit and one list of files,
with the change of the chosen file beside it (`beside.rs`). Commits is its other tab.
The phone's page is in [layout.md](layout.md#changes-on-the-phone).

- **The box** (`step.rs`, `step_view.rs`, words in `shared/fixtures/commit-step.json`) shows the first of these that is true: git
  has stopped on a conflict, a push runs, the last push did not go through, commits are not pushed, the last push arrived. It has
  one filled button. With files to commit the commit takes its place, and a quiet line under it has Push for commits that are
  not pushed, or what comes after a push. The ··· menu has Get the newest, Kept copies, Compare two versions, Change the last
  commit, Refresh and Undo all changes. The branch at the right of the head copies its name
- **The list** has each changed file once, and a tick means that it goes into the commit (`ticks.rs`,
  `shared/fixtures/commit-ticks.json`). All are ticked at the start, or only what was staged before, and then a line says so. The app keeps
  the ticks per chat until the commit, and git's staging is written then. The heading has a tick for all. A press shows the file's
  change beside the list. Its menu has Undo the changes, Show to the session, Open the file, Copy path and Leave one change out, which opens the
  editor's diff where each change is left out or put in ([editor.md](editor.md)); that is git's staging of the file, its
  tick is then half and the row says "1 of 2 changes goes in" in the place of its lines. The keys are in [keyboard.md](keyboard.md)
- **Copy**: drag over the lines of a change and press ⌘C (`desktop/app/src/diff/pick.rs`). The copy has the code without line numbers and
  signs, also from lines scrolled away. Side by side, it stays on the side where the drag began. A pull request has no selection, a press
  there opens a comment
- **Fold, hide and filter** (`desktop/app/src/diff/sift.rs`): the filter button shows the files of one language, where there are more than
  one. A file's menu has Hide this file and Fold all files, and the arrow in its head folds it to its name. A hidden or filtered file keeps its
  tick and is still committed, and the tick over the list is for the files that show. A file in conflict always shows. A line says what
  is filtered and hidden, and brings it back. Another session starts with all files. A commit, a comparison and a
  build's changes, the [review](editor.md) and a [pull request](layout.md) have the same. The phone has none of it
- **Undo** puts files back to what is staged or committed and removes new ones. The server keeps a copy first
  (`server/src/workspace/undone.ts`), and without one nothing is undone and the page says why, with Retry. A line under the files then
  offers to bring them back until the next write, and that can be undone too. Undo All asks first, one file does not. A file that
  changed since is named before its text is replaced, and that text is kept as well (`shared/fixtures/undo-text.json`). Copies are in
  `~/.mekk/undone/` for 7 days, also after a restart. An undo of one block in the editor is an edit there, and ⌘Z takes it back
- **A row** has a tick, the file's icon, name, folder, and the lines gained and lost or New, Deleted or Clash. The folder is short, as in `src/…/session`; files of one
  name show where their paths part, as in `…/web/…/session`. The tip has the whole path, and a right
  click has the actions
- **Commit**: the field "What you changed" and Commit and push, with Commit only and Change the last commit in its arrow. Without a
  remote the button is "Commit 5 files", and without a tick "Choose files", which is off. With an empty field a press writes the message (`history/commitMessage.ts`, one turn of Haiku: at most 50 characters in the style
  of the last 10) and the next press commits, so nothing is committed with a message you have not seen. The sparkle and `g`
  write one too. It describes only what is ticked, and text typed meanwhile stays. When it cannot be written the field
  stays empty and says so. ⇧⌘Enter commits and pushes. Files staged outside the chat's folder go in too: they count in the
  number, and a line names them (`shared/fixtures/also-commits.json`). Each chat keeps its own message until the app quits
- **Change the last commit** (`amend.rs`): `a` or the ··· menu puts the last commit's whole message in the field, with a line above
  it and Cancel. The button says whether files go in as well. Cancel, Escape and a switch to another chat bring back what
  stood in the field before; a message you had changed returns the next time for that commit. The entry is off for a pushed
  commit and for a merge, and its tooltip says why. It is refused when another commit came on top meanwhile
- **Push** runs on the server (`history/push.ts`), and the page asks each second how it goes (`push.rs`, `GET /api/git/push`, which runs no git), so you can leave it. It
  shows the last line the checks printed and Stop. A failed check shows its last lines, with Fix in a session, which goes to the
  open one, and Push again. When others pushed first, Pull, then push merges their work. When GitHub does not answer the
  commits stay and Retry is there. Push makes a new branch on `origin` and never forces
- **It reads git again** when a file of the chat changed, a command or the turn ended (`command_ended`), you come back to Mekk or
  you open it. While it does not show it reads nothing. The phone does the same
- **After a push** the box says what is on GitHub and where: on a branch, in a pull request, or on the default branch. Its button
  leads on: Open a pull request, Open the pull request, See what can go live when Deploy is set up and the project has a
  production place, or Sign in to GitHub. Back to the session stands beside it, and alone when nothing comes next. While the page shows it
  looks again every 30 seconds, so it also says when the pull request was merged elsewhere
- **A new pull request** (`pull.rs`) is a dialog over the page, also behind the plus of Pull requests. The server fills in the title
  and the text from the chat, and what you typed meanwhile stays. Under them are the branches, a reviewer and Draft. ⌘Enter opens it into
  the default branch, and you are then on its page. When GitHub refuses, a red line says why, with Sign in when that helps. What you
  wrote stays per chat after a close, a refusal or a switch, until it is open or the app quits
- **Get the newest** (`u`) pulls: it only moves the branch forward while all your commits are pushed, else it merges
- **Without git** the page has Start using git, which also writes a `.gitignore` when there is none. A folder without a remote has
  Ask the chat to put it there in place of Push
- **A stopped merge** (`clash.rs`, `history/places.ts`), also one started in a terminal, takes the page over. Each file shows its places under
  each other with your lines and theirs, and Keep yours, Take theirs or Keep both. Choose again takes a choice back. The
  server keeps the choices beside the merge (`mekk-places.json` in git's folder), so both apps show the same and nothing is
  written before Finish the merge, which waits for all of them. A file that changed since you chose loses its choices. One that a side removed, or that is no text, is kept
  whole from one side; one you edited by hand counts as solved. The file's menu chooses for all places and opens the editor.
  Solve in the session gives it to the agent, and Stop the merge goes back after a question
- **Stopped in a rebase, cherry-pick or revert**, the box says how many files are left, with Solve in the session and Abort, which asks first. They swap
  the two sides, so no lines are chosen here: a file opens in the editor at its first marker, and its tick tells git that it is solved. It
  asks when a marker is still in it. With none left, Continue goes on. There is no commit or push until it ends. Conflicts
  outside the chat's folder count as files left too, and a line names the first one: they are solved in a chat in the
  repository's root
- **Marks of a conflict** in what is staged stop a commit, an amend and the end of a merge or rebase. The line under the files names
  the file and the line, with Go to line and Commit anyway, which asks first: a manual can have text that only looks like such marks
- **How it went** stands under the files until the next write: "Pulled 3 commits", "Already up to date" when a pull brought
  nothing, or what was refused. A refused commit keeps its message, and the text of a hook opens at its end, where the reason
  is. A write that ends while another chat is shown changes nothing there: its commit empties its own chat's message, a refusal
  shows when you come back, and a question it would ask is dropped
- **A pull your own changes block** says so with the files' names and has Pull & keep my changes beside it, and `u` again does
  the same: git sets the changes aside, pulls and puts them back in one command. A changed file that was staged is then no
  longer staged; a new one still is. When the changes clash with the pull the line says that they are safe in Kept copies, and
  the file has both texts. Once no file is in conflict, Open the copy (`x`) stands under the files and shows that copy.
  When the merge stops on conflicts they come back once it is finished or aborted. A file in the way
  that is not in git has to be moved or deleted
- **Kept copies** (`copies.rs`, words in `copy_words.rs`, shared as `kept-copies.json`): in the ··· menu, also without git. It
  lists what was undone in the project, what a pull set aside and what was stashed by hand, newest first, in the main area. A
  copy shows its files and the change of the picked one. Bring back takes the files that are as the undo left them. A file with
  other text since says Changed since: both texts show, with Keep mine, which writes nothing, and Use the copy. After it a
  banner has Undo. When all of its text is in your files, Remove the copy leads; Remove is in its ··· menu else, and always asks
- **Commits** (`history.rs`): the tab or `h` lists the commits by day, 200 at a time, with those that are not pushed first. A row has
  the title, the branches and tags on it, the number, the person and the time. A button picks the branch or all branches. The search
  finds words in the messages, and takes `author:`, `file:` and `sha:`.
  `file:` takes part of a name, with `*` and `?` as wildcards and brackets as they are
- **A commit** (`commit.rs`) has its title, who made it and when, its message, and all its files with their changes under each
  other, against its first parent. The menu has Copy hash, Compare with main, Side by side and Hide changes in spaces. The path and Escape lead back to the same row
- **Compare two versions**, in the menus, asks for From and With: two refs compare directly (two dots) or from where they
  parted, and With can be the files on disk, with those that were never committed. Review changes in a build opens its range the same way
- Commits, a search or a commit that did not load has a line with Try again, and the rows from before stay

Branches, tags, remotes, stashes, worktrees, reset, undo commit, force push and starting a cherry-pick, revert or rebase are in
no client. A pull request can be merged on its page, on the phone and the Mac. Use git in the terminal for the rest.

### Routes

`/api/git/` runs in the chat's code folder (`server/src/workspace/history/`, `historyRoute` before `gitRoute`). A GET without
`chat=` falls back to the last viewed chat; a write whose `chat=` names a closed chat answers 404 "That chat is gone, reopen
it". The routes clients use:

- `status` (`outside` has the files outside the chat's folder that are `staged` or in `conflicts`, named as `../a.ts`),
  `stage`, `unstage`, `stage-hunk` and `unstage-hunk` (one change block, given as the index text),
  `discard` (back to the staged text) and `revert` (back to the last commit), which answer with the copy's `id` and `files` in `undone`
  and take `all: true` for the copy's title,
  `bring-back` (`id`; answers with `changed` and writes nothing when files changed since, until `force: true`),
  `ignore`, `commit` (`amend: true` is refused for a merge commit and for one any remote branch contains; a new
  mark of a conflict in the staged text is refused with its file and line until `force: true`, here and in `<operation>-continue`),
  `commit-message`, `fetch`, `pull`, `pull-merge` and `push`. The two pulls answer with the number of
  commits that came in, without the merge itself, in `pulled`, and take `autostash: true`; they, `merge-continue` and
  `merge-abort` answer with git's text in `clash` when the changes set aside did not fit and are still in the stash
- `copies`: every kept copy of the project, from all its chats and worktrees, newest first (`server/src/workspace/kept/copies.ts`):
  what Source control undid, what a chat undid or took back, and the entries of git's stash. `copy?id=` has its files, each
  `ready`, `changed` or `there`, how many have text that is only in the copy (`lost`), and `where` when they go into the folder of
  another chat. `copy-file?id=&path=` has the two texts. The ids are `undo:`, `chat:` and `stash:` with what the store calls it
- `copy-back` (`id`, `paths` or none for all, `over` for the changed ones to replace) answers with `changed` and writes nothing, or
  with `undone` as an undo does. What it replaces is kept first, and is listed when a file had changed. The files go
  back where they came from, or into the chat's folder when that one is gone. A stash is never popped and nothing is staged. `copy-remove` (`id`)
  removes one. The files of a chat's copy are written by the agent host (`host/kept/keptCopy.ts`), so that its card follows
- `next`: what Source control's box shows. `git` is false in a folder without git, then `remote`, `operation`, how many
  commits are `unpushed` with the newest 20, and the last `push`. A push that failed is left out once another commit came
- `push` with `start: true` answers at once with a `GitPush`, and the server carries it on for up to 30 minutes
  (`history/push.ts`); `next` says how it goes and `output/stop?id=` stops it. With `pull: true` it merges what others pushed first
  and pushes nothing when that stops. A second start joins the one that runs. `pushState` reads from git's text what stopped it
- The last `push` in `next` says in `leads` what comes after it: `pr` (its open pull request), `open-pr`, `live` (Deploy is set
  up and the project has a production place), `signin` or `chat`. `base` is the default branch, and `merged` says that `pr`
  went into `base`. While `next` is asked, GitHub is looked at again every 30 seconds, and at once after a pull request was opened or
  merged here or a sign-in. No answer keeps what was known
- `pull-text` has the title and text for a pull request of the branch, `branch` and `base` (`history/pullRequest.ts`). The push starts
  the writing, from the end of the chat, the commits and the project's `.github/pull_request_template.md`. Only the account of the
  chat's folder reads them; when it can't, the commits are listed
- `open-pull` (`title`, `body`) answers with `state` `open` and `pr`, or `refused`, `why` and `signin`. It asks GitHub for an open one
  first, so a second try never opens two. The sign-in is `POST /api/signin` with the id `github`
- `commit` and `commit-message` take `files`, which go in whole, and `parts`, which go in as they are staged; every other
  file of the folder is unstaged first (`history/picked.ts`). Without them they take what is staged. `parts` in `status`
  says how many changes of a file staged in part go in
- `init` starts git in the folder, with a `.gitignore` when there is none. It refuses your home folder
- `conflicts` and `conflict?path=` have the files of a stopped merge and the places of one, and `pick-side` (`path`, `hash`,
  `place` or none for all, `side` `ours`, `theirs`, `both` or null) keeps a choice. `merge-continue` with `places: true` writes them first
- `open-pull` also takes `draft`, `reviewers` and `base`
- `resolve-file` (`path`, `side` `ours` or `theirs`; `force` over a file with edits beyond the conflict markers), and
  `<operation>-continue` and `<operation>-abort` for a stopped `merge`, `rebase`, `cherry-pick` or `revert`
- `graph?skip=&limit=&scope=`: commits over all refs in date order with parents, refs and stashes, the current branch with its
  ahead and behind counts, `lastFetch`, and `operation` while git has stopped on conflicts
- `compare?a=&b=&mode=2|3`: files, patch and commits between two refs; `b=WORKTREE` is the files on disk, with
  untracked ones and without the patch. A file that `a` does not have carries `new`, and `from` and `to` are the commits compared
- `file?rev=&path=` (`INDEX` for the staged text) and `log?path=` for a file or folder, which takes
  the name literally and follows a file's renames
- `blame?path=&rev=`: line runs per commit, skipping the commits in `.git-blame-ignore-revs`
- `branch?base=`, `branches` and `show?hash=` for a commit and Compare with… on the phone
- `details?hash=`: a commit's whole message, author, date and files; `search?q=&skip=&limit=`: the commits that match

The server still has routes for the actions above that no client offers, such as `refs`, `stats`, `blob`,
`patch`, `checkout`, `rebase`, `rewrite` and the stash and worktree writes. Their rules are in `actions.ts`, `rewrite.ts`
and `stash.ts` with tests.

Every Source Control write goes through `guardedGit` in `history/guard.ts`: a git command matching a `Bash(git ...)` deny
pattern in the repo's `.claude/settings.json` or `.claude/settings.local.json`, or the user's `.claude/settings.json` (`*` and
a trailing `:*` match anything), fails with "Blocked by the deny rules: <pattern>" before git starts.

## Terminal

The terminals of a session (`desktop/app/src/workspace/terminal/`) are a page of their own, opened with ⌘J or from the Terminal
card of the session. ⌘J again goes back to the page before, and the terminals run on. The page shows the chat's `/api/terms`
terminals as pills, with New and Close beside them and Clear and Close all in the menu, each an `alacritty_terminal` grid over the `/ws?term=<id>` socket,
which reconnects after 1 to 10 s. It has 10,000 lines of scrollback, mouse selection (double-click a word, triple-click a
line), ⌘C, ⌘V as bracketed paste and ⌘K to clear, and the pty follows the page's size. The phone has a Terminal page on
the same terminals, with New terminal, Copy all and Close this terminal in its menu and the field for a command at the foot.

⌘T opens another terminal, ⌘W closes the shown one and shows its neighbour, and ⇧⌘[ and ⇧⌘] go round the tabs. Without a
terminal the page has New terminal. When one cannot be opened or closed, the page says so with Retry, and the
server's reason is under Details. A terminal that ends on its own keeps its tab, marked "ended", and its output until
Close, and Enter starts a new one in its place; a `!` command then goes to a running terminal or a new one. Text on a coloured background is drawn light
or dark, whichever can be read, and white or light grey text in the light theme is drawn dark.

A composer message starting with `!` runs as a command in the chat's terminal, opening one if the chat has none, and so does
the desktop's Run button on shell code blocks (`shared/fixtures/run-in-terminal.json`).

## Notifications

When a chat asks a question, needs a permission or finishes a turn, Mekk notifies you. On the Mac the server
shows a system notification with a sound if no window is viewing that chat, a finished turn at most once per chat every
30 seconds; clicking it opens that chat in the desktop app when `Mekk.app` is installed (the window is raised and the chat
shown, `app/menubar/Open.swift` and `desktop/app/src/shell/link.rs`), else a line says the app is not
installed.
Settings > Notifications has a switch for Needs you, Finished and Failed on this Mac (kept by the server of the computer you sit
at), and Quiet nights with its hours and the switch that lets a chat ring at night, which hold on every device. While a device
still has the old hours, a line under them names it.

Chats that wait for you have two places on the Mac (`server/src/integrations/waiting/`): the one that has waited longest,
titled with the chat and its Mac, and one line that names the others ("2 more chats wait: Gift cards and Winter prices",
`shared/fixtures/waiting-line.json`). They are the chats of Needs you, in its order, without muted ones, ones you look at
and builds before their stop time. Each app tells the server when its open chat comes in front and when you leave it (the
`front` command, and `front=` on the event stream), so a chat you leave without answering comes back without a sound. An answer anywhere removes the chat and the next one moves up. Each request rings
once, when it comes, in the place where it shows; everything else changes without a sound. `~/.mekk/rang.json` keeps
what has rung, so a restart does not ring again. Both places are sent again after the server starts.

You answer in the notification, and Mekk stays in the background. `asks.ts` in the same folder decides what it offers:

- Deny and Allow, when the closed banner holds the whole request (`shared/chat/askPreview.ts`, two rows of 40) and it can
  be undone. Else Deny and Open.
- Two or three answers as buttons, and Reply for your own words. More answers are numbered in the text. A number or a
  label you type stands for that answer.
- A plan, and several questions at once, have only Open.

Deny goes out at once. For a minute the notification then asks "What should it do instead?": your words go to the chat as
a message, and "Nothing, just stop" stops it. The request of a build's task has no such step. A press on a request that is
gone says "Already answered" and how ("You allowed it on the phone.", `shared/fixtures/answered-by.json`); the agent host
remembers the last 200 answers until it restarts.

The chats that wait on your other Macs stand there too, and an answer goes to the Mac that asked (`peers.ts`,
`answers.ts`). When that Mac is away the answer is kept in `~/.mekk/kept-answers.json` and goes out once it is back. It
has the first place with Retry and Take it back, or the line while a chat waits on a Mac that does answer. An answer is
sent only while the same request is still open.

On the phone, a chat that stops running notifies "<Provider> finished in <repo>" with the reply's first line as the body (the chat title as the sub text; the title alone when there is no reply line), and "<Provider> failed in <repo>" when it failed. A chat with an active run (tries, a build or a job) never gets the Finished notice: the run reports itself, "Build ended in <repo>" with the reason (`runNotice`; a run you stopped is silent). A muted chat sends nothing. The rule is `chatNotice` in `app/ExtrasLogic.kt`, checked against `shared/fixtures/chat-notices.json`. Nothing of a build with a stop time notifies before then (`quiet` and `quietTurns` in the live list, [runs.md](runs.md#how-a-build-runs)).

Settings > Notifications on the phone has one switch per kind: Needs you, Finished and Failed. Builds and routines follow the same three; the channels they had in older versions are removed once, and a kind stays on when any of its old channels was on (`kindsOf`). Each is an Android channel, and the channel is the only state: off removes it, on brings it back with its sound, and a channel blocked in Android's settings shows as off, with a line that says so, and turning it on opens Android's page for it (`Notifier.kt`). With every kind off the app drops its background stream. The same switches hold for pushes, Mordin's too (below).

Quiet nights is one setting for every device, on from 22:00 to 07:00 until you change it (`shared/quiet.ts`, `app/quiet/` on the phone, `shared/fixtures/quiet-nights.json`). In those hours nothing rings or shows, and when they begin Mekk's older notifications go. The chats that run, and "Notifications paused", stay off the lock screen. What waits is in the app and in the menu of the menu bar app. With "Ring when a session needs you or fails" those two show and ring as by day. An alarm you asked Mordin to set always comes.

- Each device keeps the hours itself and goes by its own clock. The newest change wins (`at`). The Macs tell each other over the stream of waiting chats (`waiting/hours.ts`), and `~/.mekk/quiet.json` holds them.
- A change on a Mac goes to the phone as a push of kind `quiet` without words. The phone compares at each connect too, and sends its own when that is newer, so a change made without a connection arrives later.
- On the phone an exact alarm (`NightAlarm.kt`, the permission `USE_EXACT_ALARM`) begins and ends the night, as Android can hold any other alarm back for an hour.
- What a chat or build ended with in the night sends nothing of its own afterwards, also when its push comes late.

When the night ends one message comes to the phone and to every Mac, with a sound, also while Needs you is off. It names the person or chat that waits first and says in a few words what else there is. Without anything there is none, and with Quiet nights off it comes at 08:00. Mordin makes it ([assistant.md](../assistant.md#morning-brief)); `waiting/morning.ts` on the Macs and `app/waiting/Morning.kt` on the phone show it.

- A Mac that is off or asleep shows it when it wakes that day. The Macs pass it on over the stream of waiting chats.
- The chats that waited in the night stay out of the two places while the message stands. A new request shows as by day.
- Go through it, a click on it and Start the day on the brief open it (`POST /api/morning/opened`). Then it goes from every device, and what still waits takes the two places without a sound.
- Swiping it away removes it there. The chats come back when something new waits.
- When none comes within 5 minutes, the chats show and ring once as by day. A Mac or phone that slept counts from when it woke.

Chats that wait for you have two places on the phone too (`app/waiting/`), with the same words, order and sound as on the
Mac: the one that has waited longest with its request and buttons, and one line that names the others, has their count
for the app icon and opens the list of chats. They come from the event stream, also while the app is open, and from
pushes. `WaitingChats` keeps them in the preferences, each with its Mac. The lists of the Mac in use replace all its
chats; those of another Mac stay only when that Mac pushes to this phone. A dropped stream changes nothing. A chat you
look at stays out until you leave it. Opening the app or a chat removes neither place, only an answer does, on any
device. A swipe hides a place until something new waits.

The buttons are Deny and Allow or Open, or two or three answers. Android shows three buttons at most, so with three
answers there is no Reply; a tap opens the chat. With more answers there is only Reply, and the text numbers them. A
plan, several questions at once and a run that stopped without a question have only Open.

The place is titled with the chat and its Mac, "Gift cards, on Studio", and keeps that Mac's address: a button or a tap
goes there, also while the app shows another Mac. When that Mac is away, it says "Your answer has not arrived" and the
answer is kept (`app/KeptAnswers.kt`), with Retry and Take it back. It moves to the line while a chat waits on a Mac that
does answer. It goes out on the next connect, on Retry, or on an alarm after 1 minute whose wait doubles to 15 minutes,
also after Android stopped the app. The page about that Mac lists it beside the waiting messages, with Undo. An answer
the Mac refuses shows why, with its words, for a minute. Stop on a running chat is never kept.

After Deny the place asks "What should it do instead?" for a minute, as on the Mac, and your words or "Nothing, just stop"
are kept too while that Mac is away. A denial that was kept itself asks nothing more. A press on a request that is gone
says "Already answered" and how (`app/waiting/AnsweredBy.kt`), or only that when the Mac is older or was restarted.

A running chat with no new event for 10 minutes (build chats 8) sends one push per
quiet spell (ntfy and menu bar) whose body names the reason: "Running <tool> for N
minutes" for a tool call that has not returned, or "No output for N minutes" (`stallReason` in
`integrations/notify.ts`). A quiet build step is also stopped and retried, and its push adds "the build step was
stopped and is retried". A chat that waits for you sends none, since it has its place already. The push is skipped while the chat
has a viewer, and goes to the menu bar only while a desktop client was active in the last 3 minutes; the stalled mark
in the chat list shows either way.

On the phone, an approval for Edit, Write or MultiEdit is titled "Can it change this file?" (or "these files") and shows the file name and "+N -M", then the first 7 changed lines (prefixed + or -) in the expanded text, so you can decide from the shade. A new or deleted file says so after its name, and so does an edit that replaces "every match" in the file. A request for several files says "Change 3 files +N -M", then one line per file, marked New, Deleted, Moved to or every match, without the folders they all share.

Any other approval shows what is asked: "Can it run this command?" with the command, or "Can it do this?" with "Open a web page" and the address, "Search the web" and the words, or the tool's name and its inputs, one per line. The agent's own description is left out. The text has 8 lines, and a line that wraps counts as more than one (`askPreview` in `app/NoticeActions.kt`). When it does not fit it says "Open to see all of it", and of an edit only the first line stays, "Change 6 files +84 -31. Open to see all of it".

Allow shows only when the notification holds the whole request and it can be undone; otherwise Open stands in its place. An edit with more changed lines than fit has no Allow either, nor does text with hidden characters: tap to open the request in the app. Deny stays. The quiet "Running chats" notification has Stop, and goes away while the chat or its build waits for you.

In the background the phone app gets these notifications only over its open event stream. When that stream has been down for 2 minutes with notifications on, it posts one quiet "Notifications paused: not connected to Mekk" notice, cancelled on the next connect or when the app opens (`app/hub/PausedNotice.kt`). An inexact alarm that may fire in Doze (`app/hub/PausedAlarm.kt`) stays armed while the app watches in the background: every 15 minutes while the stream is up, so a frozen app wakes to notice a dead socket, and 2 minutes after a drop, since a plain delay waits while the app is frozen. When Android has stopped the app, the alarm starts it again and posts the notice itself. A reboot clears the alarm and an update stops the app, so after either one, with notifications on and allowed, the app arms the 2 minute step again. With push registered at the Mac in use (Settings > When Mekk is closed, [layout.md](layout.md#settings)) there is no paused notice and no alarm.

With Mekk closed, a push from the server or Mordin becomes the same kind of notification (`app/push/PushReceive.kt`), made from the push alone, without a network read:

- A tap opens the chat on the Mac that sent it, the task, the meeting, the routine, Mordin or Sessions (`Hub.follow`). A chat that was closed is opened again from the saved chats. What is gone, or not on the phone after a sync, leaves you on its list.
- A chat's push has the buttons above. A request that did not fit in the push has only Open. Mordin's have Done, Snooze 1h, Open, Send reply, Skip, Make task or Retry; only Mordin's own address is called, and a button for another one is left out. When a call fails, the notification says why and keeps its buttons.
- The notification of a build's question shows the question and its example, from a push or the event stream (`app/BuildQuestion.kt`). Two or three answers are buttons, with the result on them when it fits; otherwise the open notification lists every answer with its result. A tap answers only while that question is open, else the notification says "Already answered" and how. A question too long for a push has only Open.
- What came over the event stream does not ring again from the push, nor the other way round: a request by its id (`WaitingState`), the end of a turn or run when both times are within a minute (`NoticeLog.kt`). A late push shows the time it was sent.
- While the app is on screen, pushes about finished chats and runs stay away; Mordin's and what waits for you show. Opening the app clears what is finished.
- The server sends no push for a muted chat ([layout.md](layout.md)). A turn inside an active run follows the rules above.
- The list of waiting chats sends one push for each new chat or request (`waiting/pushes.ts`), marked `quiet` while you
  use the desktop app. When it is answered, an `answered` push without words takes the notification away. A chat you only
  look at is not answered. The two can arrive in either order. `~/.mekk/told-phone.json` keeps what the phone was told.

Without that registration, the same notifications can go to a topic on your own [ntfy](https://ntfy.sh) server. Nothing
there can be taken back, so it gets no `answered` or `quiet` pushes, and at night only what the ring switch allows.
Set `ntfyServer` in `~/.mekk/observe.json` to its address and `ntfy` (or `AGENTVIEW_NTFY`) to the topic's full URL there,
then subscribe to it in the ntfy app. `ntfyToken` holds an access token when the server wants one. A topic on ntfy.sh or
any other server is ignored, and the server says so once at start. Tapping the push opens the chat. Mordin uses the same topic for meeting and task reminders and for the message of the morning. It sends no reminders from 17:00 until that message has come, and what fell due then is in the brief. Tasks of one profile that come due in the same check go out as one "N work tasks due" (or personal) push (first 5 titles, then "+N more") with no Done or Snooze; a single due task keeps Done and Snooze. A meeting gets a heads-up only when there is something to prep (open actions of yours from the previous one, its decisions or open questions, or a calendar link); one that started up to 5 minutes ago still gets it ("starts now"), so an 08:00 meeting is covered. A job run pushes only when it fails or when the job's prompt asks for a push; a successful report shows in the Context fold only. Open tasks roll to today each day (a rolled evening task is caught up on weekday mornings only), but only weekday rolls count toward sending a task back to review after 3.
Urgent Slack and Gmail asks that arrive while a calendar meeting runs (not all-day events, time blocks or
events with no other attendees) are held; an ask the scan marks urgent goes out during the meeting anyway. Within a minute
after it ends, up to 3 held asks go out one by one with their own Open, Send reply and Skip, more as one push "N urgent while
you were in <meeting>". Asks you accepted
or dismissed meanwhile are left out, and a queued push for an ask you already reviewed is dropped.

A chat that runs for 15 minutes without sending anything is reported once the same way and gets a slow yellow dot
in the chat list until its next message.
