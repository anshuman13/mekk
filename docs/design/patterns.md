# Content patterns

How a screen says it is empty, failed, loading or about to change something. Wording follows
[Voice and tone](voice.md); the pieces are `kit::empty`, `kit::empty_state`, `kit::loading`, `kit::failed` and `kit::note` on the desktop, and EmptyState, Loading, Progress,
ConfirmDialog and Toast on the phone.

## Empty states
- An empty list or pane shows one line: a sentence-case noun phrase with no period and at most one action ("New task").
  A whole empty page on the phone may use the centred form with a grey icon and one hint line.
- A block on a page with nothing in it is not rendered at all; only the page itself says it is empty.
- The empty state says what shows here and how it gets here, never how the feature works.
- The phone's Board: a tab without tasks shows "No tasks", with New task when there is none at all, and "No tasks match the filters" with Clear filters; a group without rows is left out
  with the hint "A task here is something you want built." and one action, New task (none in read-only mode).

```do
example: empty-one-line
```

```dont
example: empty-prose
```

## Errors
- An error says what failed and what state things are in, in one line: "Could not save the note. Your text is
  still here." It sits where the thing failed (the row meta, the field hint, the page's empty line), not in a dialog.
- A failed load offers one Retry action; a failed write keeps the user's input and offers Retry.
- Never show raw codes, stack traces or "Something went wrong" alone. On the desktop a decoder's, system's or
  server's own words stand behind Details.
- A page whose load failed never shows its empty text. Rows from before stay, under the line.

```do
Could not load tasks. Retry
```

```dont
Error 500: fetch failed at /api/assistant/changes
```

## Loading
- On the desktop a page that loads shows nothing for 300 ms, then its rows as muted bars. On the phone it says so in one
  line ending in an ellipsis ("Loading…") with a spinner above it; Home has the line alone, over its box, and Meetings and a chat have it without the box.
  Data already on screen stays while it is read again.
- A button that started work names it ("Saving…") and cannot be pressed twice. Work with a known end shows its count
  ("3 of 4").

```do
The page's rows as muted bars while it is empty
```

```dont
A spinner with no words, over the data already on screen
```

## Confirmations and undo
- Reversible actions (done, snooze, move, archive) act at once and never ask first. They offer Undo: a toast for 5 s on
  the phone (in the thread a line over the next card, so it covers no button), a note at the foot of the page on the desktop (`hub/undo.rs`), or `kit::toast` for an archived chat. Only
  the latest action can be undone.
- Only actions that cannot be undone (delete for good, send) ask, and Undo All in Source control. The question is a
  dialog (`kit::dialog` on the desktop); it states the consequence, and its button repeats the verb ("Delete").
  Deleting a chat for good has Cancel as the filled button.

```do
"Task done" with Undo beside it, after the task is done
```

```dont
"Mark this task as done?" before the task is done
```

## Validation
- Validate on submit. After a failed submit, a field is checked again on blur, and a field that is still invalid is
  checked as the user types, so the error goes away as soon as it is fixed.
- One error per field, under the field.

```do
Name is required (shown after Save)
```

```dont
Name is required (shown on the first keystroke)
```

## Saving
- A switch, a segmented control and a single pick save at once; there is no Save button for them.
- Text fields save on Enter or with an explicit Save; notes also save when you leave them. A form has one Save, enabled at rest; pressing it with invalid
  input shows the errors instead of doing nothing.
- A failed save keeps the input as typed and says so in one line with Retry (see Errors).

```do
One Save, enabled, at the end of the form
```

```dont
Save greyed out until every field is valid
```

## Toolbar actions
- A header or row shows at most 3 icon actions; the rest go in a menu. Pick the 3 most used, keep
  their order stable, and use existing codicons.

```do
Refresh, New, Filter, More
```

```dont
Refresh, New, Filter, Collapse, Sort, Settings
```

## Offline and degraded
- Panes keep the last data they had, and say how old it is while Mordin cannot be reached. A count that cannot be known
  is hidden, never shown as 0.
- After 2 s without the Mac both apps show one line over the page, "Studio does not answer. As it was at 08:10.", with
  Retry. It goes as soon as the Mac is back. No page or card says it a second time, and the Mac is always named.
- A page that could not load says only that. Buttons that need the Mac are off, and a line under them says until when.
- A phone without a network says "No network" and does not name the Mac.

## Step timeline
A turn's tool steps, one line per step on a hairline rail with a dot (`chat/transcript/timeline.rs` on the desktop, `StepsPage` in
`chat/transcript/StepsSheet.kt` on `RailRow` on the phone). A line is the tool name in muted text, then what it did, then
the number of lines, cut with an ellipsis; it opens in place to its input and output. A command without a description
reads as a plain sentence, "Ran the tests", in the same words on both apps (`chat/transcript/rows/command.rs` and `CommandLabel.kt`,
`shared/fixtures/step-label.json`). Both apps show a run
of steps as one muted line in words: on the desktop a click opens the steps in place, on the phone a tap opens them as a
page over the chat, 40dp a line. The agent's text has one size and one left edge, between steps or as the reply.
Do: one line per step, the command on open. Don't: a second line for the command,
or a pulsing dot.

## Build page
A chat with a plan or a build on the engine shows one page from the plan to the result, with the conversation at the
right (`chat/build/page/` on the desktop). It has no tabs: a drawing gives its place to the real screen once that works.
- A plan is one reading column: a large title, how it looks, how it behaves and its tasks. The head over the page and the
  conversation has the way back, the menu and Build all. A feature, a task and a large picture open in the same place.
- A build with one feature opens on it: the page of its plan, with the real screens as they come and its tasks as rows. A row
  has a mark, and a word only when it works, waits, is paused or was not built. While it runs, the head has only Pause or
  Resume.
- A build with several features opens on their list. A feature and a task open in the same place, and a line over the title
  leads back.
- The conversation becomes the session of the open task's agent, with Main session as the way back. The history takes its
  place too. In a narrow window the page and a session take turns, each with a way back.
- What needs you stands in one box over the title, and the work goes on below it. Its main button comes first.
- Each picture has the name of its screen under it, and Built once that is the real one. A screen that is built again shows
  as Drawing and Built.
- What was not built and what the review could not get fixed have the same box after the questions, with a main button, a
  second one and Show.
- A question shows alone, with how many come after it. Its answers stand under each other with a ring, each with what it
  leads to, and none is picked in advance. A click answers, with Undo. A permission has its whole command with Allow and
  Deny.
- What the build says in the conversation is a line with a mark that opens what it is about.
- What is finished keeps its page, with Open it as the only filled button. Finished work has Send back beside it.
  The text of the plan, the history, Review changes, tasks at once, Pause after this task, Resume and Stop are in the `···`
  menu, and Stop asks first.
- What the server refuses shows over the foot in its own words.
