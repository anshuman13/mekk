# Mordin, the assistant

Mordin is the assistant part of both clients: Home, Tasks, Meetings and Library, with Board and Routines, Search and the
Slack summary. The data lives on the Mac that runs Mordin ([assistant.md](../assistant.md)) and syncs to each client, so rules that
exist on both sides are checked by one `shared/fixtures/*.json` list. Rows belong to the work or the personal profile.

## Mordin

On the desktop the pages are rows of the Mordin view in the sidebar (`desktop/app/src/hub/`), with the chat at the
right. Where it has no room, each page but the Board has the Ask bar under it. On the phone Today, Tasks, Meetings, Board and Projects are the tabs of Mordin, and the rest opens from the [menu](layout.md#phone). Show (All, Work, Personal) is behind the Search page's filter icon and in Status under Settings,
and holds for every page.

The phone's Status sheet (`codex/overview/StatusSheet.kt`) opens from the menu and from the thread's line about what is broken, over the page it was
opened on, and Back from a routine opened there returns to that page. It starts
with the Setup rows, then has Activity, Routines and Settings with Sync now, a paused scan's reason and each scan, where
the failed scans come first and a calendar has Reconnect. While Mordin cannot be reached a banner says how old the data
is. While a scan is held by an account's usage limit, a line names it and the time the limit ends. On the desktop a line above each Mordin page and Memory says "Could
not sync, your changes stay on this Mac", with Retry, until a sync succeeds; edits are kept and sent then. With nothing
synced before, it says "Could not load the tasks" (or the page's own rows) and the page leaves its empty text out.
The phone saves each edit before it sends it, so what was added without a connection is still there, and is sent, after the
app was closed.

On the desktop a task's title and description, a meeting's notes, a card's title and a routine's fields save when they
lose the focus and when the app quits (`desktop/app/src/held.rs`). An open field that was not typed in follows a change
from another device and is never written. When both changed, the typed text stays in the field unsaved, over both texts next
to each other with the words that differ marked (`two-texts.json`), Keep the other and Keep this one; until one is clicked it
is kept in `gpui-unsaved.json` in the data folder, also over a restart. The other text says where and when it was written,
"On the phone, 09:38", or "Elsewhere" when the app that wrote it does not say (the hub keeps the app beside the text's time, as
`text@phone` in `field_times`). After the choice "Kept the other text" has Undo, which swaps the two, until the page is left
or another device changes the text again. Travel's notes and the Mac name in Settings follow the same rule.

The phone has the same rule for a task's title and notes and for a meeting's notes and follow-up (`codex/HeldText.kt`). A task saves when
its sheet closes, meeting notes 0.8 s after typing and on leaving the page. While the two texts wait under a field
nothing is written: closing the task or leaving the meeting keeps the typed text on the phone, also over a restart, and the
choice is there when it opens again.

A field with its own Save or Enter is never written by itself. What was typed in it is kept in the same file when the
field is left and when the app quits, and is back when the same field of the same row opens again; Save, an emptied field,
and Escape in the field drop it. This holds for the Library's new page, new claim, claim edit, Contest note and Ask (each
page has its own), for Memory's new memory, edit and file edit, and for a new task, a task's new step
and a new card's title (one per column). Enter on a claim that another device changed meanwhile shows the same choice instead of saving; after
Keep this one, Enter saves. Travel's trip and home address forms do the same: Save first reads the trip from the server, sends
its newer value for a field that was not typed in, and shows the line under a field that changed on both sides.

Saving one part of a trip sends only that part: the name, the days, one plan item (`/api/travel/plan`) or the note. A note is
sent with the text it was typed over, and the server keeps a note that changed since and answers with it. The phone then shows
both under the field, with Keep both first, which joins them with shared lines once (`travel/TripNote.kt`). An item that was
taken out elsewhere is not saved back: the phone says so and offers Add again.

### Home

- **One thing first** (desktop, `desktop/app/src/hub/home/`): what needs you first stands at the top as a sentence with its
  buttons, and the next one takes its place once it is answered or put off. Without a connection only that shows. Else the order is
  a meeting that starts within 30 minutes, full accounts, a connection that needs a sign-in or fails, chats that wait, a meeting
  that is over, asks with a drafted reply, other asks, tasks to confirm, tasks that may be done, a task that kept sliding, parts
  that were never set up, and last the
  meeting you joined while it is on (`first.rs`, on the phone `codex/overview/HomeFirst.kt`, `shared/fixtures/home-first.json`).
  Of one kind, the one whose answer is needed first comes first. With nothing left it says "Nothing needs you now", and for
  10 minutes what works again. Nowhere stands how many more wait; ask Mordin in the thread
- **When a thing comes up**: Mordin gives each ask and task to confirm a time ([assistant.md](../assistant.md#what-comes-up-when)). One it did not
  look at within an hour comes up by itself. Chats, meetings and the tasks of a meeting are never held. An ask Mordin looked at
  has the question as its title and why it matters now under it
- **What you told Mordin** (`home/told.rs`, on the phone `codex/told/`): say in the thread what you want to hear about and when, such as
  "only tell me about access requests after lunch". Mordin says how it understood you, with Undo and See what I told you. That
  opens What to tell you about, on the desktop in the command palette, where each has Remove
- **Several people at once** (`home/same.rs`, on the phone `codex/same/`, `shared/fixtures/same-ask.json`): people who ask the same are one
  card, and Read the reply opens the reply with everybody who gets it and where. A tick leaves somebody out, who then is an
  ask of their own; who also asks for more is not ticked and comes next. After Send there are 5 seconds for Undo, then
  the list says who got it. One that failed stays with Retry. The reply is read there, not edited. When the page is left
  meanwhile, Undo goes along: on the desktop in the note at the foot, on the phone over the next card. When all are
  done, one line there names everybody who did not get the reply. A request whose reply failed is a card of its own again,
  with the reason
- **Its buttons**: an ask shows its drafted reply with Later, Edit and Send, and the reply goes out 5 seconds after Send, with Undo
  meanwhile. On the desktop one that failed says why under its title and has Copy it and Retry, and a press on its text
  edits it. A question with one or two short answers and a plain permission are answered there, others open the chat.
  A reply that waits on a question to somebody has Ask Alan first in place of Edit (`home/ask_first.rs`,
  `shared/fixtures/ask-first.json`). Later asks until when: in an hour, this afternoon or evening, or tomorrow, and only times before the answer is needed. An ask or task is put off on every device, a chat or
  connection only on that one. The note after each has Undo, on the phone a line over the next card
- **Full accounts**: when Work and Personal are both at their limit Home says until when, and that Slack, meetings and
  routines wait. The third account does not count, as Mordin never uses it. Show what waits lists what the hub holds in
  the order it will run (`full` of the sync reply, `assistant/src/jobs/full.ts`). While one account has room nothing shows
- **Three rows of today** stand under it: late tasks first, then meetings and timed tasks, then those without a time. All of today
  has every row under Late, Before lunch and After lunch, then the first four without a time. The rest of those are one row, such
  as "14 more without a time", which opens them eight at a time
  (`day.rs`, on the phone `HomeDay.kt`, `shared/fixtures/home-day.json`). A task due at 00:00 or 09:00 has only its day. Home
  itself never scrolls. A row opens its task or meeting, the ring ticks a task, and Escape goes back a page
- While the chats and the setup are read, the rows of today that are stored on the Mac show under two loading bars, and
  without any there are six bars. Before you started the day it is "Good morning" over six bars
- An event on both calendars shows once. One that lasts all day does not show
- **Morning brief** (`home/brief.rs`, `home/rules.rs`, for the phone see [Thread](#thread), `shared/fixtures/morning-brief.json`):
  Home shows it in place of the rest until you press Start or one of its things. Each thing has why it matters
  today, and what was handled since is left out. What could not be read stands over them with the button that mends it.
  A meeting that starts and
  the line about full accounts stand over it. After Start its things come first, in its order. On a quiet day it says so with the first meeting, until noon
- **Cards of the brief**: a task due today has Later, Open and Keep 14:00 for it, when the hub found time for it. Each
  chat that waits has its own card. One on another Mac says so and has its answers too (`home/others.rs`, `GET /api/waiting/others` and
  `POST /api/waiting/press`); the Mac in use keeps the answer while the other one is away. A chat that failed has Later and Open chat, a build
  that ended Later and Look at the first, which opens the page of that build. Opening either ends its card
- **Go through it** on the message of the morning ([workspace.md](workspace.md#notifications)) skips that page and shows the first card at once, until
  "Nothing needs you now". While the brief is still being read there are loading bars
- **Plan your day** (`home/plan.rs` and `plan_page.rs`, on the phone `codex/plan/`, `shared/fixtures/plan-day.json`), from All
  of today while it has a task: the tasks of today get a time between the meetings, from 08:00 to 17:00. One that has a time keeps
  it, unless it has passed
  - A task without a length is asked about, one at a time, with 15 min, 30 min, 1 hour, 2 hours or Not today. The length goes
    in its title at once, as on its page
  - One that finds no room stands under Too long for today. Its page moves it to the first day with room in the next two weeks, for
    work a weekday, or does an hour of it today, which it keeps while it has the time it got
  - A cross takes a task out, and nobody else moves. Put 4 tasks in my day saves the times and moves those taken out to
    tomorrow without a time. With all of them taken out the button is Put 4 tasks in tomorrow. One Undo takes all of it back, and brings back the plan there was before. What could not be saved stands on All of today with Retry
  - Then the button is Change the plan. When the meetings fill the day, or it is over, the page offers Plan tomorrow instead,
    which leaves tasks you take out where they are. Without a task it says "No tasks for today."
  - No task starts at 09:00 sharp, which is how a day without a time is saved. A 09:00 that you type is
    saved a second later (`TYPED`), so it shows as a time
- **Titles**: a task shows its title, else the first non-blank line of its text (120 characters), else "Untitled"
  (`shared/fixtures/shown-title.json`)
- **Setup** (`desktop/app/src/hub/setup/`, on the phone `codex/setup/`): what Mekk still needs, on Home as the one
  thing, on the phone in the thread and the Status sheet, where alone a part that was never set up shows: each row of `GET /api/setup` that is not ok, as one sentence with one button. A calendar whose account is signed out has Sign in. It is read when Home
  opens and when the window becomes the active one, at most once a minute, and again after Retry,
  Check again or a sign-in. Reconnect opens the connectors on claude.ai, a terminal action runs in the chat's terminal,
  Show address opens Settings > Macs, and Show accounts, on the row for two Claude accounts with the same login, opens
  Settings > Models. On the phone Reconnect opens claude.ai on the Mac and a terminal action copies its
  command. A message then says to go on at the Mac, in the morning brief in place of the button and in the Status sheet under
  the row
- **Sign in** on the desktop: Claude shows Open page and Copy link, with which browser to open it in: the browser approves the account
  it is already signed in to, so nothing opens on its own, and the row names the address of before. The page then shows a code to paste in the row. For Codex its
  page opens at once and asks for the code the row shows. The code is on the clipboard already, and a press on it copies it again. The row goes on by itself.
  When it worked the steps close, and the account's row has the address.
  Another account than before, or one Mekk already has, is said with Sign in again first. A failure is one sentence with one button (a wrong
  code has Get a new code) and the command's own line behind Show why. Settings > Models has the same sign-in for each Claude account
  ([models.md](models.md#personal-and-work-claude-accounts)) and for Codex
- **Sign in** on the phone (`codex/setup/SignInPage.kt`) is a page with one step at a time, from Settings > Accounts or a setup
  row. The sign-in page opens in the browser at once, and Copy link is for another browser or a private window. For Claude,
  Paste code takes the code from the clipboard and sends it; a link or a sentence is not sent. For ChatGPT the page shows the
  code to type and asks the server every 3 seconds while it is on screen. The code is in no saved state, log or error
- **Phone**: the [thread](#thread) is in place of Home. What needs you, there and in Go through (`codex/overview/HomeLists.kt`), is
  the chats that wait for an answer, open Slack and mail asks without a date, and tasks to confirm, in that order with the asks
  that have a drafted reply first, and the newest first in each. Failed and finished chats are only in Sessions, and a task
  or ask with an `assignee` is on Tasks under Waiting on others
- **Go through** (phone, `codex/overview/GoThrough.kt`) shows what needs you one at a time over the whole screen, in the
  thread's order as it was when it opened. An ask has its message, the drafted reply with Edit and Send, or Write a reply (in the
  app for Slack, in Gmail for mail), and Done, Later and Not mine; a chat has its own answers and Open chat; a task to
  confirm Add and Not mine. After an action the next slides in, and Undo slides back. A swipe goes on without deciding.
  The buttons of the one that came up rest for half a second, as in [chats](chats.md).
  Only a tap on Send posts a reply, 5 seconds later so that Undo can stop it; text typed and not sent is kept as the draft. From Tasks it goes through
  every row of From people, also one that was put off before it was confirmed. The Memory page opens it with only the
  memories that wait for approval; the thread does not count those

### Thread

The phone's conversation with Mordin is one thread (`codex/thread/`), which his box opens, the oldest message at the top. It opens at the bottom, and older
messages come 50 at a time as you scroll up. Each day starts with its date and time. The hub's side is in
[assistant.md](../assistant.md#thread).

- **Today** opens with "Good morning." when its morning brief has something in it, and the row under it opens the sheet. Earlier
  mornings do not stay in the thread
- **One card at a time** (`CardLogic.kt`, `CardText.kt`): after the last message Mordin says one sentence and shows one card. The
  order is the one of [Home](#home), and its buttons stand in the card. No model runs for it. Over it is the time it
  first came up, kept on the phone
  - A meeting has Join, after which the next card comes, and it comes back last while it is on. Above it are up to two lines (`MeetingCards.kt`): the first decision of
    the last meeting in the series, and what you still owe someone who attends. A meeting with a link keeps the card for
    10 minutes after its start, another goes when it starts
  - A meeting that is over comes back once, when its summary is ready and for a day after. Mordin says what was decided, and
    the card lists the actions for you: Not mine and Add for one, Choose and Add both (Add all from three) for more. Actions
    left out of a choice come as tasks to confirm. Those Mordin was sure of are tasks already; with nothing to add the button
    is OK. Then "Added 2 tasks" with Undo keeps its place over the next card that day, until something newer is said
  - A task Mordin found done without proof it can use asks "Is this done?" with the reason, Not done and Done
  - A task that kept sliding, or the line about more than ten of them, as on [Tasks](#tasks)
  - A drafted reply has Later, Edit and Send. When the ask needs your own decision the card says
    "Suggested reply, you decide", and Edit is the filled button. An ask without a draft has Write a reply, a chat the one or two short
    answers of its question, Read the plan for a plan, Deny and Allow for a permission (Open instead of Allow when it can't be undone or is too long), else Open chat, and
    a task to confirm Not mine, Later and Add. A tap on the card opens what it is about
  - A reply that waits on a question to somebody has Ask Alan first in place of Edit, which is then on the task. It shows the
    question for 5 seconds with Undo. Once the question went out the reply says that you asked, with the time under it. When it could
    not be sent the reply stays as it was and says why (`codex/AskFirst.kt`)
  - While a drafted reply is the card, text in the box changes it ("make it the 18th", `DraftChange.kt`): the same card shows the
    new draft and what changed, and the draft is saved on the task. The chip says Change draft, and a tap on it picks Task or
    Ask instead. A text that is a question or a task goes its usual way. A failure is a line on the card, and the text stays
    in the box
  - After a tap on Send the card says "Goes out in 5 seconds" with Undo (`codex/SendWait.kt`), then "Sent to Ada" with the time and a
    link, over the next card until something newer is said. The phone does the waiting: if the app closes during it, nothing is
    sent, the draft stays, and the app says so when it opens again
  - A reply that did not go out says why over its card, with "It is still here.", Copy it and Retry. A tap on its text edits it
  - Later asks "Until when?" in a sheet, and a line over the next card says when it comes back, with Undo.
    What the other buttons did and why a reply did not go out is said there too (`LastDone.kt`), only the last of them. A reply you are writing keeps its card in place
  - Without a card it says "Nothing needs you now.", with how many tasks are late, the next meeting and All of today
    (`codex/overview/DayPages.kt`). While a question waits for its answer the card is away
- **The morning brief** is a sheet over nearly the whole thread, with its button at the bottom (`BriefLogic.kt`, `BriefSheet.kt`, `codex/overview/BriefRules.kt`), for work and
  personal together when both show. It has what Home on the Mac has. Start closes it, and a row puts its
  card on top until that is handled
  - Go through it on the message of the morning shows the first card without the sheet. When the brief is not there yet it is read first, for
    at most 15 seconds
  - The cards of a chat on another Mac, a chat that failed and a build that ended are in `Elsewhere.kt`, with the same rules as on the Mac.
    Opening a chat on another Mac changes over to that Mac, with the line that leads back
- **A question** gets its answer in the thread. Until then a spinner says what Mordin is doing, and Send is Stop, except
  while a task is typed. The phone syncs every 2 seconds while a question is open or a job runs, else every 30
- **An answer** has up to three rows for what it rests on: a task, meeting or Library page opens in the app, a link in the
  browser, and one about money opens Finance, without an amount. A long press has Copy and Open as chat, which starts a
  chat with the question
- **An answer from the other account** has a line under it: which account answered, why, and what is missing, such as Slack
  and the work calendar. With both accounts full the question says "Mordin reads this at 12:10." and is answered then
- **A question that failed** says why. It has Try again, as a stopped one has, while no other
  question runs
- **A longer job** is one card (`JobCard.kt`, `RowCardView.kt`) with its steps, which are done and Stop. It asks with
  "Waiting for you", up to two choices and Stop beside its title. Meanwhile the box answers it, also with a photo in it,
  as the Answer to Mordin chip shows; a tap on the chip goes to Ask something new and Task. The result has Open, and Make a task until one is made. A failed or stopped
  job has Try again. Work on code has Start session, which opens a new session on the Mac with the text filled in; when it
  comes beside a result the button is in the open result. A job holds back neither questions nor Mordin's next card
- **A proposed routine** (`RoutineCard.kt`) has its name, its time in words and when it tells you, with Change and Start. Nothing is
  saved before Start or the form's Create. Change opens the routine form filled in, without tools. A started one has Open routine
- **A routine that found something or failed** is one card with Open routine; a long result has Open, a failed one Try again
- **Without a connection** the question stays under "Not sent. Your question is kept here." and goes by itself once Mordin
  answers, also after the app was closed. The line at the top says which Mac does not answer, with the last sync time
- **A typed task** is your words, and under them where the task went: "“Call the bank” is on your list for tomorrow at
  10:00.", with Open and Undo. Undo puts your words back in the box, and is there until the task is changed, done or a day old.
  The message goes when its task is deleted
- **Work and personal**: a message has the profile of the filter, else of the chip, else the guessed one. With the filter
  on only that profile shows. With both, a line under an answer says which it was asked as

### Ask bar

Text that ends in ? or starts with what, how, can and the like is a question; anything else becomes a task
(`shared/fixtures/question.json`, on the phone `codex/AskModeLogic.kt`). On the desktop a question opens a new chat, on the
phone it goes to the thread, and only one with a photo opens a chat, unless a job waits for an answer. A chat gets
the open items and the recent meetings' commitments (work), or the next days of personal meetings (personal), in the
guessed profile. Typed text shows the Task or Ask the agent and Work or Personal chips, and a tap switches each; on the
desktop an empty bar shows one recipe on Home and Tasks, none elsewhere: Prep
next meeting within an hour of one, Draft my weekly update on Thursday and Friday afternoons, else Suggest an order for today, What's
next or Wrap up my day.

A task is read as Add task reads it ([Tasks](#tasks)): the time and Work or Personal stand over the box while you type, and a
press on the time takes it off. After it Mordin says where the task went, with Open and Undo, and Undo puts your words
back.

On the desktop a question that does not reach the server goes back in the bar with one line saying why, and the page
stays; the chat opens once the server has it.

On the phone the bar is under the thread only (`codex/overview/AskBar.kt`) and grows to 4 lines. A file or a canned question from / is
always for Claude unless you tap the chip or a job waits for a photo. A file stays on the phone until Send
(`codex/overview/AskFiles.kt`) and goes before the words. When it does not arrive, both stay in the box under "Not sent" with
the reason and Retry. Messages show above the bar and above a chat's composer, also with the
keyboard open.

The phone's bar also has a mic, with the same row as [a chat's](layout.md#phone) while it listens.

### Tasks

Both apps have the same pages with the same tasks in the same order (`desktop/app/src/hub/tasks/pages.rs`, on the phone
`codex/tasks/TaskPages.kt`, `shared/fixtures/tasks-page.json`). A heading has no number behind it.

- **Tasks** shows at most five for today, then the three that come next. Late tasks count as today, the oldest first, and
  take at most two of the five while today has others. Then come tasks with a time, then those without: what people ask
  first, then by rank. When one is ticked off the next moves up
- **All of today** is the page Home opens, **The week** and **All tasks** open from the lines under it. All of today has no line
  when all of it is on the first page. Opened from Tasks on the Mac, Tasks stays marked in the sidebar. On the phone Today has the line to it. A day without a task has only a sentence, with the time of the next meeting
- **The week** is the next seven days. The desktop has them beside each other with five tasks a day, and under each other in a
  narrow page. The phone lists the days that have something, with two tasks each. "All of Friday" opens the day
- **All tasks** has one search and one filter: Open, From people, Waiting on others, No date, Finished, Work and Personal.
  Open has five of this week and three of what comes later, and leads to the rest. The search covers the finished ones too
- **No date** has the oldest first, with since when each is there. That is the first change of the task, and one from before
  `source` kept its time comes last. **Finished** has a month at a time, and nothing is ever deleted by itself. A task you
  dropped after it kept sliding is there too, where it can be opened again
- **Waiting on others** holds a task with an `assignee` and an undated one that starts with "Waiting on" or "Waiting for"
- A row is the ring, the title without its estimate, one line under it and at most one time. The line is the first of: the
  day it was first due when it has moved to a later one, who asks, the steps, the repeat, the meeting it came from, the note. A late task says how late it is, in red
- **A task that kept sliding**: after three moves the hub leaves a task where it is, and Tasks, Home and the phone's thread ask
  about the same one, the oldest first. The question says when it was first due and has Drop it, Another day and Do it today. The
  last two make it a normal task again, with no earlier moves
- **Many old tasks** (`desktop/app/src/hub/tasks/old.rs` and `ask.rs`, on the phone `codex/tasks/OldTasks.kt` and `OldPage.kt`,
  `shared/fixtures/old-tasks.json`): with more than ten there is one line instead, "40 tasks were due while you were away", and
  Go through them. That page has them oldest first with ticks, Tick all, and Another day, Drop and Do today for the ticked
  ones. Do today asks once more above ten. One Undo takes the whole answer back, and those that could not be saved
  stay ticked with Retry.
- **Add task** is one line, "call the bank tomorrow 10". It reads a day and a time, a repeat ("every monday 9"), a length (30m)
  and #tags, and Work or Personal by the words, unless the page shows only one of them (`parse-when.json`, `quick-add.json`,
  `guess-profile.json`). Under the line stands what it read. A press on the time takes it off, and one on Work changes it
- The words of a new task are kept until it is added or they are cleared, also when the app closes. Leaving in the middle
  says "Your words are kept", with Go on
- Without a connection a new task is on the list at once, with "Only on this device so far", and no message about the sync or the connection stands over the page while it waits
- With no tasks at all the page offers Add task and Choose what Mordin reads, which opens the connectors of claude.ai. When nothing is due it says so
- On the desktop the first page never scrolls. In a low window it leaves out what comes next, then the end of today
- An edit the phone cannot write to its storage says so, with Retry
- A search that leads to a task is kept in the recent searches of [Search](#search)
- "- [ ]" lines in the notes are the checklist (`task-checklist.json`)

**A task's page**, the same on both apps (`tasks/task.rs` and `task_view.rs`, on the phone `codex/sheets/TaskPage.kt`):

- It has the title, the note, the steps, then one row for each of When, First due, Takes, Repeats and From that has a
  value. From opens the meeting, the chat or the message. The buttons are Move and Done
- The menu has Add a step, Say how long it takes, Repeat, Give it to Mordin, Make it work or personal, and Delete. Add a step
  opens an empty line that Enter adds, with the next one after it. A length is 15 or 30 minutes, 1 or 2 hours, or half a day
- **Move** has Tonight 19:00 until then, Tomorrow, Next week, Pick a date and time, and No date. The calendar starts at this month, and
  a time is optional. The line after it says where the task went, with Undo. The rule of a repeating task moves along
  (`cadence.json`), and a task you had not confirmed yet is yours with it
- **First due** is the day the task was due before it moved to a later one. A press shows each move with its day and
  whether you or Mekk did it (`task-moves.json`). The hub keeps the list in the column `moves` (`shared/tasks/moves.ts`)
- A question from a person shows who asked, when and where (`task-from.json`), their words and the answer Mordin wrote. You change it in place, and
  Send waits 5 seconds for Undo
- **Give it to Mordin** starts a chat with the task as its first message (`task-chat-prompt.json`). It leaves the task open, so you
  say yourself when it is done
- A closed task says who closed it, when, and the words Mordin went by, and only has Not done. A task opened that way
  gets `keep-open`, and Mordin never closes it by itself again
- A text that another device changed meanwhile shows both and asks which one to keep

**Desktop** (`desktop/app/src/hub/tasks/`): the keys are in [keyboard.md](keyboard.md). They act on the task of the open
page, else only on a listed task.

- In the week a task is dragged to another day, or moved with ⌥← and ⌥→. It keeps its time of day
- ⌘-click, `x` or Select in the row menu starts a selection. `d`, `s` and Delete then act on all picked rows, and taking out
  the last one ends it
- A row opens the task's page in the middle with no field focused, so a letter never lands in the title: `d`, `s` and Delete
  act on its task and Enter edits the title. The path at the top and Escape go back to the list at the same place. A chat
  from the task opens beside it
- A press on the note writes it, and leaving it saves. A web address shows as a short name and opens on a press
- The note's field has only the text around the steps and the "Repeats:" line, which have their own rows. A save puts what
  was typed back between them and leaves every other line as it was; text typed right where steps stand goes before them.
  A "- [ ]" line typed in the note becomes a step (`desktop/app/src/hub/tasks/parts.rs`)
- An estimate such as "~2h" is not shown in the title, here and on the other pages. The saved title keeps it, at the
  end once the title or the estimate is edited, and a "~30m" typed in the title replaces it
- A task due at 00:00 has only a day and shows no time. Moved to today, it still has only the day; a task with a time that
  has passed gets the time it is now
- Repeat has Every day, Every weekday, the weekday and the day of the month it is due, and once set Does not repeat and
  Skip to the next time. Done, also on Home and for a selection, adds the next copy
- The row menu (the button at the row's end, or a right click) has Open, Select, Move to today when late, Move, Not
  done or Restore, Make it work or personal, and Delete. The week's tasks have it on a right click
- Every action shows a note with Undo, for the last action only; ⌘Z does the same. A task edited again since then keeps that edit

It has no reminders, priority or tag fields, estimate suggestions, time log, focus timer, drafts or History.

**Phone**:

- A row swipes right for Done and left for the next morning. A long press has Mine and Not mine where they apply, Move to
  today, Move to tomorrow, Select, Make it work or personal and Delete. A selection has Done, Move and Delete
- Add task opens from New task at the top of the page and from the app's shortcut. Mordin's box adds one too (Ask bar)
- A tap on the title or the note edits it in place. The length ("~30m") is not in the title's field and the repeat rule is not
  in the note, and an edit keeps both
- Priority, tags, reminders and time spent are not shown. They still sync, and an edit leaves them as they are

Rules Mordin and server keep:

- No source adds an ask, promise, job task or meeting action again when an item with a similar title (and the same person)
  is open or suggested, or was closed in the last 30 days ([assistant.md](../assistant.md), Cross-source dedupe)
- A Slack or Gmail ask is an open task in its source group, one per thread, with its draft and up to 3 `solutions`. A
  dismissed thread is not added again. The Slack scan does not suggest an ask in a DM where I sent the last message
- A meeting action stays until you add it or say it is not yours, however old the meeting is. Not done on a task the done
  check closed adds `keep-open`, which stays
- A task a chat creates with the `tasks` tool has the source `chat` and a link to that chat
  (`shared/fixtures/chat-session-of.json`)
- Goal rows and the tasks' `goal` links stay in the database but show nowhere

**Approvals** on the phone: a drafted reply shows the exact text that goes out with Edit and one button that sends it, the
same in the thread and in Go through (`codex/DraftedReply.kt`) and on the task's page (`codex/sheets/TaskAsk.kt`). All send through `ReplyEdit.send`, which waits
5 seconds for Undo. A mail is answered in its own thread, from the account it came to
([assistant.md](../assistant.md#changing-a-draft-and-sending-a-mail-reply)). An ask can have up to 3 suggestions
(`suggestions.json`); Send posts the text as shown. A task or a meeting action to confirm is a row with the ring in the
colour of what needs you: a tap on the ring or a swipe right adds it, a swipe left is Not mine.

### Slack summary

The desktop page (`desktop/app/src/hub/summary/`) says when Slack was last summarized. Below stand the asks to review under Waiting
for you, the latest brief with its lines by channel (a heading with #, else the chat a line links to, else the heading above it, `hub/summary/brief.rs`), and Chats read: direct messages, channels, and threads with a mention
of you, each with its last message. Today, This week, Last week and This month choose the chats by their last message. An
ask opens the task, and a line or chat opens Slack. Copy takes the brief as Markdown, and Summarize posts
`/api/assistant/slack/summary`.

### Search

Tasks' search and the Search page use one task search, run on `shared/fixtures/task-search.json` by every side.

- A task or note matches when every query word is in its title, notes, people, source or tags. A # word matches tags only
- An @person word also finds meetings with that person, and is a required word for library pages, claims and routines
- Filters in the query narrow task hits: `is:open`, `is:done`, `is:note`, `is:review`, `is:unassigned`, `due:today`,
  `due:overdue`, `due:week`, `#tag` and `@person`. An unknown value stays a plain word. Filter chips add and remove them;
  one `is:` and one `due:` can be on together. The phone's Search page has them behind the filter icon beside the field,
  under Show; one that is on leads the row of scope chips, and a tap on it there takes it off
- Open and suggested tasks come first, then unassigned, notes and finished ones. In each group rows with every word in the title
  come first; finished ones show the day they were finished, and with `is:done` the newest is first. Meetings rank by title, then today's, upcoming and past. Library and routine hits rank by title, then newest
- Matched words are bold; a snippet shows only when the title has none of them (`snippet.json`)
- On the desktop a meeting found by a decision or a person shows that decision or the names as its snippet
- Scope chips All, Tasks, Meetings, Decisions (desktop), Transcripts, Library and Routines show their counts on the desktop.
  All shows 5 per group with Show all (Show N more on the phone); a scope shows 50 at a time. A scope without hits falls back to All
- Transcript hits come from Mordin, which keeps each transcript's text
- A blank field shows the 5 last searches with Clear, kept per device, on the phone also Recently opened
  behind one line. The desktop keeps them in `gpui-search.json`, which Search and Tasks share

On the desktop the field has the focus. ↑ and ↓ mark a hit without leaving it, and Enter opens the marked hit, or the first
one. / or Escape goes back to the field. The filter chips are in a menu beside the field, on the Tasks tab and while one is
on. A hit names its profile only when Personal hits show too, and a task due on a day without a time shows only the day. A
transcript hit opens the meeting at the match.

Decisions is a group of its own on the desktop, newest first. Every word must be in the decision or its meeting's title, and
an @person must have been in the meeting. The muted line has the meeting, its day and "Maybe changed" when a later
decision may have replaced it, and a decision opens its meeting at that line. A meeting found only through a listed decision shows on the
Meetings tab, not on All.

### Related while writing

On the phone, typing in a task or in a meeting's notes shows up to 3 wiki claims, past meetings and Slack tasks of the
same profile that share at least two key words with the line.

### Meetings

Mordin imports the calendar every half hour. In each day, two or more routine meetings (in a series, with no notes,
summary or actions) fold into one row (`shared/fixtures/meeting-fold.json`); the desktop never folds today's.

**All meetings** has what was held, by month, with the newest two open and a line that opens one more. An event that is in
both calendars stands once, and a calendar entry without people or a call only when something came out of it. The rules and
their cases are the same on both apps (`meetings/find.rs`, `meetings/MeetingFind.kt`, `shared/fixtures/meeting-find.json`):

- One search looks in the names, the people, what is written about a meeting and what was said in it. Each hit has one
  line on why it was found, such as "Alan: The training is a week before." A hit from the transcript opens those lines,
  with Open the meeting for the rest
- One filter: All, With tasks to approve, Without a summary, This month, This year or Choose dates. It counts for what was
  said too: the hub's search takes `from` and `to`
- When nothing is found the page says where it looked, with Search all months and Clear

**Decisions** has at most five lines, the first decision of the meetings that decided something last. A meeting that ended
within 3 days without a summary stands there too, at most two, as "The summary is not ready yet" or "The summary could not
be made" with Retry. All decisions has every one by month, with a search over the decision, the meeting and its people.
A decision that a later one of the same series may have changed (the Library's rule) opens a page with the later one.

Before a meeting and while it runs its page has Join, Prep and my notes with the 1:1, Standup and Decision templates
(`notes-templates.json`). The kinds of summary are in `summary-template.json`, and the last kind of a series is suggested. Links in the transcript keep their
text (`readable` in `assistant/src/meetings/transcripts.ts`). A meeting without a transcript is retried 8 times, or 4 when
the previous meeting of the same title had none.

**After a meeting** (`meetings/after/` in both apps, cases in `shared/fixtures/after-meeting.json`) the page has the summary,
three decisions and the tasks to approve:

- All tasks are ticked. One button adds the ticked ones, and with none ticked it says None are mine. More than three have a
  page of their own. A press on a task changes its words, its day or who does it. Undo brings the list back with the changes
- Who does this? has at most six people: those of the meeting, then the ones of most meetings in the last 90 days. A search
  finds everybody of a meeting or a task, and a new name can be added. The task has the tag `not-told` until its message
  is copied
- Transcript, Notes, What others do, Links and pins and Your tasks are pages behind their own words, and so is Follow-up,
  which on the desktop has a button. Follow-up is a text to change and copy, open in mail on the desktop and share on the
  phone. It follows the tasks until you change it, then it is saved in `follow_up`. Copy agenda before a meeting opens the same page, saved in `agenda`
- The transcript has a search with "3 of 10" and the way to the match before and the next. On the desktop Enter goes to the
  next and ⇧Enter to the one before
- A press on a sentence of the summary has Pin, Make a task and Copy. A pin stays when the summary is made again
- Without a summary the page says why, over the notes, with Look again, Stop and Use my notes. Another kind of summary is in
  the menu, and the old one stays until the new one is there. A look goes on when you leave the page
- For a week the page asks whether you were on the microphone of the room, then only the menu does

**Prep** has my open actions, decisions and open questions from the related meetings. Copy agenda opens all of it as a
Markdown checklist, made without a model call.

**Series** (2 or more past meetings with the same title): how often, when and with whom in one line, then three things still to
do (my open tasks, then what others took on in the latest meeting), three decisions, All its meetings by month with a line
on what each was about, and Open the next one. The whole series on a meeting opens it.
**Person**: their commitments, open questions, decisions with Copy, and meetings. Questions stay
listed until resolved; resolved keys are kept in `~/.mekk/questions-resolved.json` (newest 500).

**Points to raise** (desktop) with a person wait for the first meeting with them after they were raised, show in its Prep
and on the person's page, and count as raised once that meeting ends.

**Desktop** (`desktop/app/src/hub/meetings/`):

- The list starts with Now and next (`groups.rs`): what runs and the next one today, with the people and Join from 10
  minutes before the start until the end. Under it Tasks to approve has the last two meetings with tasks that wait, and a
  line to all of them. Then come Today, Tomorrow and each day of the next week. The days behind
  show only for a topic, newest first. A past row says what came out of it: "2 decisions · 1 action for you"
- The magnifier opens All meetings. The ••• menu has All meetings, Decisions, Load, Week and the tracked topics
- Before a meeting and while it runs its title, time, Join, Copy and Calendar stay in view while the page scrolls. "3 people"
  has the names in its tooltip, and a click lists them to open a person's page. The page starts with Prep, 7 rows until Show
  all, and Notes
- Notes save 0.8 s after typing and on leaving the field, and then say "Saved" for 2 seconds. The templates show while the
  field is empty
- Add an action, at the end of the page or behind Your tasks, reads a due time from the text. Unticked `- [ ]` lines in saved notes get an Add actions button
- A meeting opened at a decision or a transcript line scrolls to it and marks it for 2 seconds
- On a person's page each group shows 7 rows until Show all. Back from a meeting opened there returns to the
  same scroll place with the same groups open
- A click on an action opens it on Tasks
- An action's row menu has Edit (opens it on Tasks), Move to tomorrow, Not mine, Assign, New Linear issue, Copy as message and Delete
- On a meeting's page the row menu of a decision, an open question, or what someone took on has Make task and Raise with a
  person. A pinned text has Unpin, and Make task in its menu
- A meeting's row menu has Open, Open calendar and Open series
- Each change shows a line with Undo until another change or page replaces it
- A row of a decision has Copy, Open meeting and Add to Library in its menu, which proposes the decision on the page it or
  its meeting names, or on a new proposed page with the meeting's name
- **Load** says how many hours of this week go to meetings, coming ones included, and how far that is from the average of the
  earlier weeks with meetings, over a bar for each of 8 weeks. Where the time goes has the series of the last 4 weeks with
  their hours, how often and how long they met, and the decisions and actions that came out, when there are any. A calendar entry
  without other people or a call, such as a flight, is no meeting here. It is sorted by hours or by Least
  came out of it. Most time with is folded under it
- **Week** is a report of one week, Monday to Sunday: Done, Decided (by meeting) and Still open. Still open
  has each task once with why: it waits on someone, slipped from a day of this week, comes from a meeting of this week, was
  moved 3 times or is over 30 days old. Sent mail without an answer is there too. `‹ ›` steps to earlier weeks, which have
  only what belongs to them. The icon copies the report as Markdown, and the row menu of what waits on someone has Copy a
  nudge
- Track a topic keeps words as a chip on this Mac (`gpui-topics.json`) with how much is new since the last look. A chosen
  topic narrows the list; one alone also shows its open questions and its history of meetings, decisions and claims
- The person page starts with their Slack DM summary, Waiting on you, Unanswered mail and open tasks, and ends with the
  Library claims that name them (`person-inbox.json`)

To review also has the actions nobody took. There is no Not mine list, and a person's page has no pinned texts or Copy as Markdown.

**Phone**, in addition:

- The list (`meetings/MeetingList.kt`) starts with a card: the meeting that is on or comes next, one line on who waits for
  what, Prepare (a chat that gets you ready) and Join. An all-day event and a focus block are never the card. Join shows
  on the day of the meeting only. "Show 3 earlier today" opens All meetings. Then come the
  meetings of the next 7 days by day with the time at the left, 7 rows until Show more
- The magnifier opens All meetings. The ••• menu has All meetings, Decisions, Open questions and People you wait for. A
  chip names the picked one of the last two, and a tap on it goes back to Coming up, where the app also starts. A
  question swipes right for Resolve and a person for Copy nudge
- A long press on a meeting has Notes and Open calendar. The header's + takes notes for a meeting without a time
- Tasks to approve stands under the card with the last two meetings that have any, and a line to all of them
- Before and during a meeting its page (`meetings/MeetingPart.kt`) has Join, what others wait for from you, what you wait for
  (`meetings/MeetingWaits.kt`), then your notes. A section without content does not show. The headings to start from show
  while you are in the empty notes field
- Then the page asks if you are on the room's microphone only from an hour before the start until the end, and only when
  the meeting or an earlier one of its series was recorded in a room
- Each page behind a meeting that is over is a route of its own, `meeting:<key>#part=<name>`, so Back returns to the meeting.
  The menu also has Ask the agent, Ask about this meeting (`meeting-ask-text.json`), The whole series and Earlier meetings
- An event without other people or a call link opens a short Event page
- An open action swipes right for Done and left for Later, one to confirm right for Add and left for Not mine, an unassigned one left for Not mine; a long press
  on the heading confirms or dismisses all of them. A long press on an action has Not mine, Assign, Move, Copy as message, New
  Linear issue (opens Linear's form in the browser) and Delete with Undo; a tap opens its task
- Until a meeting is over, Show links, series and more has what was decided and asked before it with related claims, the
  pinned texts, the links, Add an action, Series and people, Unassigned, Others took, Not mine and Ask about this meeting.
  The More menu has Ask the agent, Open calendar, Copy agenda, Copy as Markdown and Delete notes
- The person page (`meetings/PersonUi.kt`) has their name in the header with Copy as Markdown. It starts with what waits
  for you, where the ring and a swipe right are Done, their Slack DM, unanswered mail and open tasks, and has the claims
  that name them. Groups show three rows, then Show N more
- It has no series value or points to raise

### Board

A planning board of tasks in Unrefined, Backlog, In progress, Done and Canceled. You move them by hand, and a
build moves its own: to In progress when it starts and to Done when it is built (`server/src/board/builds.ts`). The rules are in
`shared/board/board.ts` and `shared/board/sketch.ts` with `shared/fixtures/board-*.json`. What the
list shows and the search finds is in both apps (`rules.rs`, `BoardLogic.kt`).

On the Mac it follows Linear: a list of all tasks in groups, or cards in columns. The phone opens on a list of what waits for you
with one button, the tasks in progress (five, then Show all) and the projects, with a tab for each status behind its menu. Each
device remembers how it shows them.

- A card is an `items` row with status `card`, so it syncs and shows in Search, as Board or Canceled, but not in Tasks or Today.
  The search of Tasks finds it too, without a tick: it is done on its own page
- The stored columns are `ideas`, `planned`, `building`, `done` and `dropped` (Canceled). A missing or unknown value is Unrefined,
  and `check` from before is In progress
- Canceled is for a task you no longer want. It is picked where every other status is, comes last, and has Undo. Its group in the
  list starts closed. A cancelled task does not count in the progress of its project or its task, is never built, and does not make a
  project by itself. One whose project is gone stands under No project when the list is grouped by project. A cancelled subtask
  stays under its task, and a subtask of a cancelled task stands alone until that task is back. The `board` tool can cancel a task,
  and finds cancelled ones only when it asks for `dropped` or an id
- A new card lands in Unrefined, also when an agent makes it with the `board` tool; the plus of a column makes it there
- The board has every card, work and personal; Show does not apply to it
- A project is the card's `group_name`. It can have a row of its own, an `items` row with status `project`: `title` is its name,
  `text` what it is for and `board_order` its place. One that only cards name comes after those, by name, and gets its row when its
  summary or place is changed. The finished ones are last. It is Not started, In progress or Done. A rename writes the new name to all its cards, and Delete leaves them on the board without a project
- What waits for you, on the phone, comes from `GET /api/board/waits` (`server/src/integrations/waiting/board.ts`): the builds and plans made from
  tasks of the Board, on all Macs that answer. A question comes first, then what was not built, what is built and a plan, and of two
  of a kind the one that waits longest. A build that ended goes once its chat was opened. A question of a build for the night is
  there at once, and a muted chat counts too
- A task that a build put in Unrefined by itself has `idea` 1, until you open or move it. The one that waits longest is on top
  when nothing else waits. While the Mac does not answer the top part is left out
- Open tasks without a project stand under No project, after the open projects
- Done, picked on the page of a task, closes it to the Board with Undo, wherever it was opened. A subtask goes back to its task
- Find a task has every typed word in the title or the text, subtasks too. Those with all words in the title come first, then by
  status. Done ones are folded under the month they were done, and open when only they match. Cancelled ones
  are folded last. When nothing matches, the words become a task in Unrefined at once, with Undo, or go to Search
- A card with `parent` is a subtask of that card and has its project. There is one level: a card whose parent is gone,
  cancelled or a subtask itself stands alone. Subtasks are on the page of their task, and on the Mac also in the list and the columns, behind the
  name of their task. They start in Unrefined
- A project is as far as its tasks, and a task as its subtasks: the share that is done, rounded down, without the
  cancelled ones. Its mark is grey before anything started, then yellow, and green when all are done. Nothing moves a task to Done by itself
- On the phone the filter of the columns shows one project or all, and a new card gets the filtered project. The desktop keeps its
  view, filters and display options in `gpui-board.json`, the phone in its own settings; the `briefs` row `board-view` of older versions is ignored
- A card shows its title, its project and how many of its subtasks are done
- In a card's text a sketch is a line of its own, `![Order](sketch:refunds/order)` (design and screen), and an image is
  `![till](/path/till.png)`. The old line `Drawing: Order in .mekk/designs/refunds` reads as a sketch when it names exactly one
  screen of that design. Every other line is text and comes back as it was
- The server serves a sketch only while the card's text links it (`GET /api/board/sketch` with its versions, `/sketch/file` for one
  of them). `GET /api/board/designs` lists what a card can link and `/designs/file` gives the newest version of one. A client
  sends the ids of the card, the design and the screen, never a path. The designs are those of the card's repo; a card without one
  uses the repos of its project's cards, else those of the whole Board. A task that is not made yet sends its `project`
- The designs of every Mac are on the Mac with the hub too (`server/src/board/share.ts`, `held.ts`). Each server looks for changed
  designs every 30 seconds and sends the versions that Mac lacks to its `~/.mekk/board/<project folder name>`
  (`POST /api/board/held`, `/held/file`). A sketch or a list of designs shows the newest of what is on this Mac and there, and
  what is here while that Mac is away. A change first brings in the versions this Mac lacks. Images in a task stay on the Mac they
  were added on
- An image put in a task goes to `~/.mekk/task-images` (`POST /api/board/image`) and stays there, unlike a file attached to a
  chat. `GET /api/board/image` gives an image of that folder or one that the card's text links
- A change to a sketch (`POST /api/board/sketch` with `change`, `server/src/board/draw.ts`) goes with its pinned notes to the task's
  own chat: the last of the card's `chats` that is in the design's project, can write and runs no build, else a new one that is
  saved in `chats`. The chat writes the next version, earlier ones are put back if it touched them, and what is asked meanwhile is
  for the version after it. A turn that fails or draws nothing keeps the text and notes, and a `change` without any sends them again
- `newest` copies an older version as the next number, and is refused while one is drawn. `draw` (Draw one) makes a design with one
  screen from the task and has version 1 drawn; the app puts its line in the text. It is a phone screen when the words name a phone
- `GET /api/board/sketch` has `drawing` while a version is drawn or after it failed (`~/.mekk/board-drawings.json`), and a `sketch`
  message tells the apps when it is being drawn, done or failed
- A build chat started on a card's spec in the card's repo links itself to the card (`server/src/board/link.ts`) and never
  moves it

**Desktop** (`desktop/app/src/hub/board/`): the views Active, Backlog and All tasks, with the filters and the display options at the
right (`bar.rs`, `display.rs`). What they do is in `looks.rs`.

- A filter is by status or by project, with several values, as "is" or "is not". The ones that are on stand in a bar under the views,
  and the end of the list says how many tasks they hide
- Display options choose the list or the columns, the grouping (status, project or none), the order (by hand, title or created), which
  done and cancelled tasks show, subtasks, empty groups, and what a row says. A dot on the button says that something was changed, and
  Reset puts it back
- The list (`list.rs`) has the groups In progress, Backlog, Unrefined, Done and Canceled. A group folds, and its plus makes a task
  there. A row has its status, title, subtasks, project and the day it was made
- The columns (`view.rs`) are 340 px wide, each with its count, plus and a menu with Select all, and the board scrolls sideways when
  they do not fit. A column without tasks shows only while a card is dragged, or with Show empty columns. A card moves by drag or with
  ⌥ and an arrow. A drag near an edge scrolls the column or the board
- X, the tick at the left of a row, or a click with ⇧ or ⌘ picks tasks (`picked.rs`). A bar at the foot says how many, and Actions
  (⌘K) changes their status, adds them to a project or deletes them. A right click has the same for the task under it, or for the picked
  ones when it is one of them. Every change has Undo

The search (`find.rs`) opens with ⌘F or /. Its words, marked row and place stay until you leave the Board.

A click or Enter opens the task as a page (`task.rs`): title and description, and Status and Project at the right. Its header has
the way back: the Board, with the project or the search it was opened from, or the page of a result. The list and the columns stand
where they were on the way back. A task has its place in its list or column (`1 / 4`), and Next and Previous. Both texts are saved while you type; when another device changed the same text, a line under the
field asks which one stays. The Project menu has New project, which asks for a name; a project
is there as long as a task is in it. New task is the same page, empty, with Create task, which needs a title and waits while an
image uploads. An image or a change that is on its way when you leave a task still ends up in it. What was typed there waits on
this Mac until the task is made. Escape leaves a field first and then the page.

In a page under 820px wide Status and Project stand under the title.

Under the description are the subtasks, which fold away: a click opens one, a right click has the statuses and Delete, and the
plus opens a field that makes one with each Enter. A subtask has the way back to its task in the header and no Project.
Resources lists the sketches of the task and the chats that drew them, and its plus links a sketch, draws one or adds an image.

Projects (`projects.rs`, `projects_view.rs`) is a page under Board in the sidebar: a row for each project with how many tasks it has
and the share that is done, the finished ones last. Its display options group by status, order by name and leave the finished ones out.
A drag or ⌥ with an arrow moves one. A right click has Build, Rename and Delete, and the last two have Undo. Build starts a new chat
with the open tasks in its box, not sent.

A click opens the project. Overview has its name, a summary, its status and a description, all but the status to type in: the summary
is the first line of the project's `text`, the description the rest. Tasks is the same list as the Board's, without the project. The
cards at the side, which the button at the right hides, say its status and how many tasks it has, were started and are done.

- A sketch in the description has a bar with its name, its versions and Larger, over a picture of the page in the app's theme
  (`pictures.rs`, made as the pictures of a build's drawings are). It shows the newest version until you pick another, and
  shows a newer one when the server says that it is drawn (`sketch`). Its menu has Open in Design (the chat that drew it), Replace and Remove from the task,
  which leaves the design alone. A sketch whose design is gone says so and offers Link another
- Larger fills the page with the sketch itself, in a web view (`larger.rs`): a pinch, ⌘ with the wheel, or plus and minus zoom
  it, a drag moves it, and Escape or Back closes it. A click on the picture opens it too
- Under the sketch, also in Larger, stands "What should change in this sketch?" (`refine.rs`). In Larger a tick box,
  a choice or a part that opens works as drawn, and any other click pins a note, which shows only on the view it was pinned on. The notes are listed over the field and go along with the next change. They belong to the version they are pinned
  on and stay until the app closes, and typed text stays until it is sent. A task that is not made yet has no field
- The bar says "Drawing version 4" while the chat draws, and "Next: ..." over the field what was asked meanwhile. The new version
  then shows in the same place. A version that failed says why, with Retry, and its text and notes are back where they were
  typed (`shared/fixtures/sketch-kept.json`)
- The version menu has "Make version 2 the newest" while an older version shows and none is being drawn
- Draw one asks for a line of text and has version 1 drawn from it, the title and the description. In New task it makes the task
  first and opens it
- Link a sketch opens a list of the project's designs with small pictures and a search (`link.rs`). Images come in with Add image,
  a paste or a drop; a right click on one takes it out. Each goes under the line with the caret and the links already there, and
  typing goes on where it was (`shared/fixtures/task-line.json`)

**Phone** (`codex/board/`): the Board is laid out as in Linear's phone app. Board and Projects are
two of the tabs of Mordin, whose dots have New task or New project and what More has below. The Board's own tabs stand over its list. A task and a project have a round Back, More and a large title, which gets small in the header as the page scrolls
(`BoardFrame.kt`).

- The tabs are All tasks, Active (In progress) and Backlog (Backlog and Unrefined). The icon in the chosen tab opens the filters
  (`look/LookFilter.kt`): project and status, each with one value or more. A tap on "is" turns a filter around
- More has Find in view, Display options and Copy link. Display options (`look/DisplaySheet.kt`) are the grouping, the order, which
  done and cancelled tasks show, the sub-tasks, the lines of a title and what a row shows. `look/Look.kt` has the rules, the
  same as the desktop's `looks.rs`. This phone remembers all of it, and each list keeps its scroll place while the app runs
- Canceled is the last group and the only one that folds.
- A tap on a row opens the task; the status changes there. Find in view (`BoardFind.kt`) is a page of its own, whose words and place
  stay while a task is open over it

A task (`TaskPage.kt`) has no bottom bar: its title, a panel with Status and Project, the description, Sub-tasks and Resources, which
are its sketches and the chats that drew them (`TaskParts.kt`). A tap in the panel opens a picker over the page. More has Copy, Edit
task, Link a sketch, Draw a sketch, Add image and Delete task, with Undo. Both texts are saved while you type, with the same question
as on the desktop when another device changed them.

New task (`NewTaskPage.kt`) starts in the project that the Board is filtered to, and has the panel and the icons for a sketch and an
image above the keyboard. The arrow makes the task, and waits while an image uploads. What was typed there waits on this phone until
the task is made, which then shows on top of its group.

Projects (`ProjectsPage.kt`) lists them with what they are for and how much is done, under In progress, Not started and Done, with its
own Display options. A project (`ProjectPage.kt`) has two tabs. Overview is what it is for, to type in, and its state. Tasks is the
list of the Board with only its tasks. More has Copy link, Build, which opens a new chat with the open tasks in its box, not sent,
Edit project for its name, and Delete project.

- A sketch opens from Resources over the whole page (`SketchFigure.kt`), live in the web view that a design has there, with the same
  versions, menu and gone state as on the desktop: a pinch zooms, a drag moves, and Back closes it
- Under it stands the same field as on the desktop (`ChangeBox.kt`, `SketchAsk.kt`), with "Drawing version 4",
  "Next: ..." and Retry over it. A tap on it pins a note as in the design step, and "2 notes to send" lists them. Typed words
  stay until they are sent, also when the app closes; notes stay until it closes
- Draw a sketch opens a sheet for the line of text. In New task it needs a title, makes the task and opens it
- Link a sketch is a list as high as the window, with small pictures and a search (`LinkSheet.kt`). Images come from Add image or the
  keyboard; a long press on one takes it out

### Library

The wiki is built from claims with sources (Slack, Linear, PR, Doc, Meeting, Chat). A page belongs to Teams, Projects,
People, Practices or Pages; claims without a page are Memory, which has its own page.

- **Index**: a search over pages and claims, New page, Propose claim (phone), Ask (a new chat with the claims), Review,
  and the sections with Needs review marks. Memories are left out of the index and of Review
- **Index on the desktop**: the claims to review, then Recently changed (the 5 pages whose title, summary or claims were
  edited last, left out when there are no more than 5), then the sections, 7 pages each until Show all. A row shows the
  page's newest claim, after the day in Recently changed, and Needs review at its end in every list. A search lists claims first, with the words marked and the page's name below, 7 until Show all,
  then pages; a click on a claim opens its page at that claim
- **Index on the phone** (`codex/wiki/WikiIndex.kt`): a search, one row "3 claims to review" while any wait, then the pages
  by section, five each and then "Show N more". A page's muted line is Needs review when it does, then
  the day and the text of its newest claim. It has Archive on a long press.
  New page and Propose claim are in the header's +, Notes, Ask and Review claims in the More menu
- **A page on the phone** (`codex/wiki/WikiUi.kt`) has its name in the header. A tap on a claim shows all of it and its
  dates. A proposed claim swipes right for Approve and left for Reject, an old one for Confirm and Retire, and a long
  press has Edit, Cite, its chat, its other sources, and the tasks and meetings that name it. Review has the same swipes
- **Claims to look at**: claims and memories untouched for 90 days (Stale, `stale-claims.json`), claims a later decision may have changed (Maybe changed,
  `drift-claims.json`) and the newest current claims. The desktop index has them as a folded Needs a look, 3 each until
  Show all; it also has Archived with Restore. On the phone Review has a chip for each, with Confirm and Retire
  on a stale claim, and a search lists the archived pages it matches with Restore ("archived" lists all of them)
- **Page**: claims by heading, with what they replaced, similar claims (`similar-claim.json`) and the tasks and meetings
  that mention the page (`claim-mentions.json`), and a folded Older. A page with proposals has Approve all and Reject all.
  On the desktop it reads as text, each claim over its source and date; a source that all claims of a heading have stands
  once under them. The header says when the page last changed and has Propose, with Ask and Archive in its menu
- **Claim actions**: Approve, Reject or Replace it on a proposal; else Confirm when stale, Edit, Cite, Resolve on a contested
  claim, Retire or Restore, each with Undo. Contest is on the desktop only. There the first ones are icons on a page's
  claims, on hover and on the claim the arrow keys are at, and all are in the claim's menu (… or a right click), with Open for a
  source that has a link
- **Memory** never expires by age. A new memory is saved at once and replaces one it restates; a page has Propose, which
  saves a proposal for Review
- **Review** lists every proposal for a page with filter chips per source, and leaves a proposed memory to the Memory page; picked claims are approved, or rejected with a
  reason, in one step (`review-batch.json`)
- **Review on the desktop**: one claim has the focus. A approves, R rejects, S skips, and the next one follows; after the
  last come the skipped ones. The bar at the foot has the same three, and acts on the picked claims once there are any. A
  row shows the claim, its page (over the card when it has 2 or more, with Pick all), where it was said as a link, and
  what it replaces. A chat without a name is left out. Undo goes back to that claim. The chips are left out when all proposals are for one page
- Mordin proposes claims from meetings and Slack channel decisions of the last two weeks, and up to 3 stated preferences
  from a chat idle for 5 minutes ([codex-wiki.md](../codex-wiki.md)). It does not propose a claim like a rejected one, from
  a source you mostly reject, or about one task, file or ticket

The desktop shows what mentions a claim only on the claim the keys are at. The desktop page is `desktop/app/src/hub/wiki/`; it has no rename, Notes, or opening of a mentioned task or
meeting. The phone also has Notes, Rename, Copy as Markdown, Open chat on a claim a chat proposed, and swipes to approve
and reject. In read-only mode it hides every write.

### Memory

What every new chat is told. The page asks about one memory at a time, and All memories lists the rest. Both apps show the
same question in the same words (`shared/fixtures/memory-ask.json`, `memory-from.json`; `hub/memory/ask.rs`,
`codex/memory/MemoryAsk.kt`).

- **What it asks**, the first of these that there is:
  1. A suggestion, newest first: "May every new chat remember this?" with Approve, Edit and Reject. It says which chat it
     came from and your words there, and what it takes the place of
  2. Two memories that disagree: the same words with other numbers, or a "never" in one of them. Each has Keep this one;
     below them are Write it again, which saves one memory in place of both, and Keep both, which does not ask again
  3. "Is this still true?" with the reason, Still true, Edit and Retire. It asks when a chat found something newer, or
     when a memory over 90 days old was in no new chat for 30 days while others were. It asks about one a day at most, and
     not again for 90 days after an answer
- **Nothing to ask**: a search over All memories. Before the first memory, a field to write one
- **+** saves a memory at once, in place of one it restates
- **All memories** has one search and a filter: All, Work, Personal, Waiting for you, Folders and Retired. A row is the
  memory alone, pinned ones first, then the newest (`memory-groups.json`), 20 rows and then Show more. A row says Work or
  Personal only when both have a memory with the same words. A search under All covers everything, files too, and one
  that finds nothing offers Clear search
- **One memory** has its own page, from a row, a search hit, a `wiki:memory` link or an answer in a chat
  ([chats.md](chats.md#memory)): the words, where they came from and which chats are told them (up to 6000 characters fit,
  `memory-page.json`). The ••• menu has Pin, Open the chat it came from and Copy
- **Edit** puts the words in a field on that page, over the sentence they came from. After Save the page says "You changed
  it" with the words before (`before` in the `doubt` column), and a contested memory is contested no more
- Save, Retire and Restore lead back to the list with one line and Undo. A restored memory counts as new
- **A folder** has a line for its rules and one for each memory file (`memory-files.json`); a file opens with its text and
  Edit. Forget, for a memory file, is in the ••• menu. Both have Undo, and the files need the Mac. A file's page says when
  it is like a memory you rejected, repeats one or is old (`memory-marks.json`)
- **Without an answer from Mordin's Mac** the page shows its copy, how old it is and Retry, and has no answers. Save
  asks the Mac first, and words that could not be saved stay in the field with Retry, also after the app was ended
- Every answer has Undo, which brings the question back. The next question's buttons rest for half a second

#### Memory on the desktop

`desktop/app/src/hub/memory/`. The page stands alone, with no list in the side column.

- **By keyboard** A approves and R rejects the suggestion, and ⌘Z goes back to it. ⌘F or / opens the list, where ↑ and ↓ go
  through all rows, also those out of view
- In the list Enter opens the row, and ↓ on the last one shows more. A on a suggestion that replaces a memory opens its
  page, which shows the old words
- A folder's files are read when it opens and after an edit. A file an agent changed meanwhile is not written over

#### Memory page on the phone

More > Memory (`codex/memory/`). The same pages as on the desktop, with the answers at the bottom.

- The list starts with the side the app shows. Back leaves a field without saving; there is no Cancel
- While the Mac does not answer the line at the top says so, as on every page
- A folder in the Memory sheet of a chat also has Add a rule

The card a chat shows about what it learned is in [chats.md](chats.md#memory).

### Routines

A routine is a prompt Mordin runs on a schedule. Its row shows the schedule in words and the next run (the phone's row is
below). One without a prompt never runs: its row and page say "No prompt, does not run" in place of the next run, and it is
never queued (`job-no-prompt.json`). A job held by its account's usage limit says until when (`job-held.json`). Run now runs
it once within a minute, also when it is off.

A job's page has the name, When (`job-schedule.json`), the prompt, Only push when it found something, and its runs newest
first with their output. Mordin stores each run's cost. A job with a repo opens an unattended chat in a new worktree
instead, sandboxed to it, and nothing is pushed until you approve it ([autopilot.md](../autopilot.md)).

- **Desktop** (`desktop/app/src/hub/jobs/`): the list has the failed routines first, with the reason in the muted line, then
  the others by their next run, then those that are off (`job_place`). Only a failure has a badge; running and queued stand
  in the muted line. Common cron lines read as words, "Every 30 min, 08-17 on weekdays", and any other shows as it is
  (`cron_words`). Run now shows on hover and in the row's menu, with Delete, which asks first and has Undo. A page has Run
  now, the switch and a menu with Rename and Delete in its header. When is one line that opens to the kind buttons, day and
  time, or a custom line Mordin can run (Custom starts as once, an hour from now). Then the runs, each with its result, when
  it started and how long it took. An opened run has its first line in full, then the rest of the output and the cost; a
  failed last run is open from the start. The prompt and the tasks the job added come
  last. It shows the account and where the job runs but cannot change them.
  After Run now the page asks Mordin every 5 seconds until the run has ended, so it is seen to start and to end. New
  routine asks for the name, then Enter goes to the prompt; keys in [keyboard.md](keyboard.md#pages). It is saved with its
  first change (`is_change`), and one that is left before that is not kept
- **Phone**: everything that runs by itself is on this page (`codex/jobs/RoutinesUi.kt`, groups and order in
  `RoutinesLogic.kt`). First the routines, the failed ones on top with their next run and the first line of why, seven and then "Show N
  more". Then Watching with "Reply for me in Slack" ([autopilot.md](../autopilot.md#modes)), and In chats with the timers
  and repeating checks agents set in open chats, by their next run (`GET /api/crons`, read when the page opens and when a
  chat starts or ends a turn; a tap opens the chat). Last, "Show N off or finished" with the routines that are off and the
  one-off ones that will not run again; one that failed stays on top for a day
- **A phone row** says when in words, also for a cron line: "Weekdays 07:30", "Every half hour, 08 to 17"
  (`ScheduleWords.kt`). A line that has no short words says Custom schedule, with the next run. A long press has Run now, Disable
  and Delete
- **The phone's form**: the header's +, one of the four presets of an empty list, and the settings rows and instructions
  on a routine's page open it (`codex/jobs/RoutineFormUi.kt`): Instructions, Name (a new routine takes it from the first
  sentence until you change it), Repeats, Day, Time, the push switch, Account (Auto runs on the profile's account) and
  Allowed tools (`toggle-connector.json`). Nothing is saved before its button, and only what
  changed is (`job-edit.json`). A one-off or cron schedule shows as Custom and stays unless Repeats is changed. Repo and
  provider keep pickers of their own on the page. A run has Copy output, Search and Ask the agent (`run-ask.json`)
