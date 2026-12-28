# Runs

Every build and every coding job of Mordin ([autopilot.md](../autopilot.md)) is a run, kept in the host in
`~/.mekk/runs.json` (active runs and the latest 100 ended ones, each with its last 50 rounds) and served at
`GET /api/runs`. A run that ends pushes "Build ended in <repo>" or "Job ended in <repo>" with its reason, unless you
stopped it or the chat is open. A pending approval marks the run paused until the answer.

A Claude chat runs its builds on the engine, from a plan to a page with the result. Codex and OpenRouter chats still use
[the old loop](#the-old-loop), and so does a Claude build from before the engine until it has ended. Builds that ended there stay readable.
A Claude chat that works unattended cannot start a build.

`/build [auto] [until HH:MM [find more work]] [helpers N] <request or spec path>` starts a build in either (`shared/build/build.ts`).

## The plan

A build is made from tasks in Backlog on the Board, and each task is one feature. The chat's agent gets a task ready there: it reads `~/.mekk/build-guide.md` (source `server/src/guides/build.md`), asks one question at a time, writes what you agreed on into the task and moves it to Backlog when you say yes. With `/build auto` it asks nothing.

Then it calls the tool `build` (`agent/tools/build.ts`) with `plan` and the tasks in order. A task that is not in Backlog, or does not say what to build, is refused (`board/builds.ts`).

- `plan/fromTasks.ts` makes the plan. The check command is the last one the project used when none is given.
- What you agreed on goes, whole, into a file per feature: `.mekk/builds/<build>/<feature>.md`. The server keeps `plan.json` beside `state.json` in `.mekk/designs/<slug>/`.
- When the turn that made a plan ends, the chat says "The plan is ready" (`PlanActs.turnEnded`). That line has the id `<slug>:plan:<when>`, for the apps to open the plan from, and is there again when the chat is loaded. Until Build all the chat needs you with "Build plan", except while it works.
- `newCheck` marks a check command that no plan of this project was started with. A plan that starts by itself names such a command in the chat.
- `before` lists what could stop the work at night, to ask one at a time (`plan/before.ts`), such as a check command no build of the project has run. `settle` answers one, and `approve` with `night` is refused while one is open. By day Build all does not wait for them. An answer stays until its command or question changes. "Run no check" builds without a check.
- Any other tool that needs your permission still asks during the night. That request holds only its own feature.
- `battery` in the plan and in the `BuildView` of a build with a stop time says that the Mac runs on its battery (`integrations/battery.ts`). It is read with each request.
- Build all approves the plan and the check command by one hash. A new plan or an edit of its files ends the approval. `takeApproved` hands an approved plan to its build once; after that it no longer changes. Build all then starts the build in the chat and moves its tasks to In progress. When that fails the plan stays approved and says why.
- A plan from before 26 December 2026 has parts with tasks, drawings and decisions of its own. It still opens and can be built, with an agent for each task.

`GET /api/build/plan?chat=&slug=` gives a `BuildPlan`, the newest of the chat without `slug`. `GET /api/build/plan/file?chat=&slug=&name=` gives one drawing or picture. `POST /api/build/plan?chat=&slug=`
takes one `PlanAct`: `choose`, `change`, `notes`, `settle` or `approve` with the `rev` on show. `plan.at` on the session changes when there is something new to read.

## How a build runs

The engine (`server/src/session/build/engine/`, [architecture.md](../architecture.md)) runs a build beside its chat: no row of its own, and no turn of the chat's agent.
Three agents work on a feature, one after the other:

1. The Planner (`engine/planning.ts`) reads the code as it is then and adds to the feature's file what it decided, the sketches and the tasks. It has the sketching skill in its brief. The sketches are `.mekk/designs/<slug>/<screen>.v<N>.sketch.json` ([Sketches](tools.md#sketches)) and need no approval, since they follow what you agreed on. `plan_done` is refused with the reason when the file or a sketch is wrong. A task without a sketch and with at most five lines goes without a Planner. A feature that is too much for one chat gets its tasks in groups, `### <group>` under `## Tasks`, with `After: <group>` for what has to be there first (`shared/build/featureFile.ts`). A task in no group, or groups that wait for each other, are refused.
2. The Builder (`engine/brief.ts`) does all tasks in the file, or those of one group. Each group has its own Builder, one after the other, and its tasks stand under its name on the Build page. When the chat passes the limit for shortening between two tasks, Mekk shortens it and the same Builder goes on; it is told to keep what the next tasks need, and it wrote that in the file. After each `task_done` the build runs the check command on what changed since the last one, with that commit in `MEKK_SINCE` (`verify` then leaves out files that came from main and prints only failures), and commits it with the task's name as the subject (`engine/lane/pieces.ts`). An error goes back to the agent. The ticks in the file say how far it is, so a new agent can go on after a lost one or after Start over. After the last task the last Builder opens the app once and compares its screens with the sketches.
3. The Reviewer (`engine/stepBrief.ts`) built none of it. It names the group of each bug, and that group's Builder gets it; without a group the last one does. See below.

All three get one rule for tests (`TESTS` in `engine/brief.ts`): core logic only, and the project's own rule comes first. The Planner names a test on the task that needs one, the Builder writes no others without a reason, and the Reviewer deletes a new test the rule does not ask for and writes one that is missing.

When an agent has to ask you, the history of the build keeps the reason its provider gave.

Files that lay changed in the build's own folder before are never committed. The engine merges the commits, and the check command runs once more on the whole feature.

| Event | What happens |
| --- | --- |
| The turn ends while a command or helper runs | Nothing. The task stays open. |
| The turn ends with nothing running and no call | One line asks the same agent to finish or say what blocks it. The second time the task needs you. |
| Lost connection, usage limit, crash or restart | The same session goes on where it was. A build keeps the account its chat had at the start, and the plan's card says "Runs on Personal" when that is not the chat's own. |
| No activity for 8 minutes | The agent is stopped and resumed once. The second time the task needs you. A helper's work and new output of a background command count as activity. |
| A merge conflict | It goes back to the same agent. |
| A failed check | It becomes one task of the feature, with the end of the output. |
| Start over | A new agent gets the task. |

A blocked task stops no other task.

A build has features (`engine/features.ts`): the parts of its plan, or one without a name for a spec without a plan. They are built one after the other, in order, and only tasks of the same
feature run side by side. A feature that only waits for an answer lets the next one start, and a task that a feature needs from a later one is built early. Each feature is `waiting`, `running`,
`paused` or `done`, which follows from its tasks and its review.

- Pause on a feature that has started stops the agents at once and holds the whole build. On one that has not, what comes before it is finished first, and the build stops there. Resume goes on in the same sessions. Another paused feature stays paused, and a finished one cannot be paused.
- A feature added to a build comes after the ones there: `build` with `add` takes a task from Backlog (`plan/joinPlan.ts`), and `add_feature` adds one with only a text and its tasks. The build keeps its own check command.
- Tasks you add go to the feature "Added later". What a check or a review finds, and a screen you send back, goes to its own feature.
- A build saved before it had features gets them when it is loaded.

- `/build <request>` asks the chat to work it out and plan it, and Build all starts it. With `auto` the plan starts at once. `until`, `more` and `helpers` are kept with the plan. `approve` in `POST /api/build/plan` takes `night`, with the stop time and, for Find more work, the prompt.
- `/build <spec>` typed by you starts that spec and approves its check command. When the command changes later, the build asks before it runs one.
- It builds in the chat's own worktree, else in the chat's folder. `helpers N` is the number of tasks at once.
- A chat can have several builds. One goes on at a time, and the next begins when it has ended or was stopped.
- A task waits for those on its "After: task N" line (`schedule.ts`). They have to stand above it in the spec.
- With `until` no task starts after that time, and what runs is finished. What you ask for later (Send back, a problem to fix, an answer, Start over, a new task or feature) is still built, with the tasks it comes after (`afterStop`). The rest waits for Build the rest or a new stop time. When all is built earlier the build ends, unless it was started with Find more work.
- Find more work comes with a prompt (`more`): what to look for. The plan suggests one from its features and what stays as it is (`morePrompt`), and you can change it. `/build until HH:MM find more work` uses the suggested one.
- The search starts when your own features are built or wait for you, and work you answer goes on beside it. A fresh agent takes the task in Unrefined that helps you most, or a problem it saw in the app, works it out with its questions and a sketch, and saves it on the Board (`look_done`). It changes no code, and nothing is built from it before you have looked.
- The build looks again and again until the stop time or the weekly limit, also after a search that found nothing. The next search is told where the earlier ones looked. After a search that failed it waits 15 minutes (`SEARCH_AGAIN_MS`). A search that runs at the stop time finishes.
- A build with a stop time keeps what happened by the clock, in `night` of the `BuildView` (`engine/night.ts`). `look` marks the lines about the search.
- `why` in the `BuildView` says in one line why such a build ended, is paused or waits: everything was built, nothing more was found, the 5-hour or weekly limit, a restart, a failed check, nothing was finished, your pause or your answer. After the stop time it names what is still built, such as "Goes on until Mute a chat is built". Without `why` the build simply runs until its stop time.
- Nothing about a build with a stop time rings before that time, on the phone or the Mac, also not a question, a failure or its end (`host/night/night.ts`). At the stop time each such build sends one notification with how things stand then: how it ended, or what still waits for you. One that ended before that time is told then too, but a stop time up to the end of the quiet night leaves it to the message of the morning. Which builds have something to say is kept in `~/.mekk/held-notifications.json`, so a restart loses nothing.
  Taking the stop time away sends it at once. Messages you write in the chat yourself still ring, except in a build that runs in the chat itself.
- A build with a stop time keeps its Mac awake until it ends (`host/night/awake.ts`), also when "Keep Mac awake" in the menu bar app is off. A closed lid or an empty battery still ends that.
- At 95% weekly usage (`BUILD_CAP_PCT`) no task starts, and what runs is finished and merged. The build then ends with the recap alone and says "Weekly usage reached 95%" in the chat, the
  history and the result. It does not go on by itself: after the reset, `/build <spec>` starts the open tasks, and so does an answer, a message, a new task, Start over or Send back in the ended build. Before the reset those are refused. Past its stop time a build then goes on with only what you asked for.
- With `auto` a blocked task waits for nobody: the build ends when nothing else can go on, and an answer opens it again. The check command always waits for you.
- Each reviewed part, each question and the end leave one line in the chat. They are made from the build's state, so they are there again after a restart. A question also marks the
  run as "needs you" and goes to the phone with its answers (`question` in `PushExtra`).
- A permission a task asks for is in the chat's `pending`, with "Task N" under its question, and is answered there with the usual commands. It waits until you answer, by day and at night, also with `auto` and after the stop time. It holds its own task and that task's files (`asks` in `engine/types.ts`), and other tasks go on in its place. After your answer the task goes on at once, so for a while one task more than `helpers` can run. A review that asks holds only its feature: the next one is built and reviewed meanwhile, and nothing is merged while the review reads on after your answer. A search or recap that asks holds nothing either, but the build ends only after your answer. Without git nothing runs beside one that asks. A message typed in a task's own session goes
  through the build. Stop, a model change and the like are refused there.
- What you write in the chat is for the chat. Its agent has the tool `build` to read the state, add a task from Backlog, pause or stop the build, or pass on what you said (`agent/tools/build.ts`).
- "Pause" typed in the chat stops the agents at once, and "pause after this task" and the Pause button let the running tasks finish. Closing the chat leaves the build running; deleting it stops the build.
- The branch is not pushed at the end.
- `notBuilt` on a feature or a task says why it was not built and `from` when it can go on, with the acts you have (`engine/notBuilt.ts`). A task that failed has it while the build still runs, the others once it has ended. `out` marks what you left out.
  - Build the rest (`build_rest`) goes on with everything that was not built, also after the end and without a stop time that has passed. What failed is tried again. While a build still goes on after its stop time, it tries only what failed again and keeps the stop time. A question still waits for its answer, and what you left out stays out.
  - Leave it out (`set_aside`) takes a task or a feature with all of it that is not done. It works after the end and at the weekly limit too.
  - Remove (`remove`) takes out a small change the build found and has built. One commit on the build's branch undoes its commits (`makeRemoval` in `engine/lane/merge.ts`), and `removed` marks it. It works after the end and at the weekly limit, but is refused while an agent works, or when later work or your uncommitted changes are in the way.
  - `full` says that the weekly limit is reached and until when. Send back and Build the rest are refused then, so the page shows neither.
- `set_aside` ends the wait for a task: the spec marks it `[~]` with the reason, what comes after it is not started, and the build ends without them. An answer, a message or Start over takes it back.

When the tasks of a feature are merged, two steps run before the next feature starts (`engine/features.ts` says when, `engine/end.ts` what follows). They have numbers over 1000 (`STEP_FROM`):

1. Check: the server runs the approved command once in the build's folder. The command is what compiles the full app and runs the integration tests. A commit that passed already is not checked again.
2. Review: a fresh agent that built none of it reads the feature's commits, uses every action, state and error in the built app, and compares each screen with its sketch in light and dark. A screen of several features is looked at after the last one that changes it.

What the review finds goes one of four ways (`review_done`):

| It finds | What happens |
| --- | --- |
| Something small and local, where the file or sketch shows what is right | It fixes it itself. Mekk runs the check and commits it, and the recap lists it, since no one else has looked. |
| Something agreed on that does not work, broke, can lose data or is unsafe, or a fix that changes saved data or how the apps talk to the server | It goes back to the Builder, in the same chat. |
| Something real that the feature works without | It becomes a task in Unrefined. |
| Something the feature's file does not settle | You find it in the recap, and the build goes on. |

A failed check goes back to the Builder too. When its chat is gone, or was in another folder, the fix starts in a new one. Then the check and the review run again, and that review tests only what was fixed and what it may have broken. A difference in looks alone never starts another round.
It ends early when a fix changed nothing or the stop time or weekly limit is reached. What is still wrong is then in the result, and the build goes on. A screen you send back gets the same steps. When a feature is done, its task on the Board moves to Done.

At the end of the build a recap says per feature what works now and how to try it, what is left for you and what was not checked. A step that gives no result does not hold the build: the result says so. Only a check that you have to clear, such as a
folder on another branch, waits for you. "Final check: skip" leaves out all but the review of the drawn screens. After the stop time the steps still run, and add no tasks.

The Builder opens the app once, when the feature is done, and only when it has sketches. Until then it starts no app, emulator or test server, which `AGENTS.md` repeats. The pictures of the review are copied to `built/` in the design's folder, and they take the place of the sketch.
No screen waits for you to say Good. Send back works once a screen is built, also after the stop time and after the end, but not in a stopped build or at 95% weekly usage. It adds a task with your note and the differences in the screen's part, and the build
goes on.

The routes take `chat` and, for another build than the one that goes on, `run`. The types are in `shared/protocol.ts`.

- `GET /api/build/run` gives a `BuildView`: the features in `parts` with their text, state, screens and what works now, the tasks, what runs and comes next, the open question about the check command, the screens, the checks and reviews with their `feature`, and every build of the chat. Once
  the build has ended, `result` has what you can do now, what is left for you, what was not checked and the open problems, with the work it found by itself in `found` apart from what you asked for in `parts`, from the recap and the state (`engine/result.ts`). Read it
  again when `specAt` of the run changes.
- `problems` in the view has what is still wrong in the features that are done (`engine/problems.ts`), all differences of one screen together. The act `problem` leaves one as it is, or has it fixed again with `again`, also after the end.
- A task with `fix` mends what a check, the review or you found wrong. `fix.task` is the task whose screen it is, and `back.differences` of that screen is what the review found. A done check has its `result`.
- `questions` in the view has everything that waits for you in one shape (`engine/questions.ts`): the check command, a permission or question of a task, and a blocked task or step. `needs` has the text, the whole `command` and what each answer leads to, and no answer is
  chosen in advance. A `request` is answered with the chat's `permission` or `question` command, the check with `check`, and the rest with `answer`. The chat's agent can read them but not answer a permission or the check command.
- `GET /api/build/run/file?name=` gives a drawing or a real picture by the name in the view.
- `GET /api/build/run/history` gives the decisions. `GET /api/build/run/task?task=&try=` gives what a task's agent did, paged with `before` and `limit` as `/api/chat/events`.
- `POST /api/build/run` takes one `BuildAct`: `answer`, `message`, `check`, `good`, `send_back`, `problem`, `set_aside`, `remove`, `build_rest`, `start_over`, `add`, `add_feature`, `pause`, `resume`, `stop` or `set`. A refusal is a 409 with the reason.

`/api/runs`, the live list and `/api/chat/build-flow` give such a build as a normal run, so apps without its page still show it.

## Build page on the desktop

A chat with a plan or a build on the engine shows one page with the conversation at the right (`desktop/app/src/chat/build/page/`). One head lies over both (`head.rs`): the folder, the way to the open page, the `...` menu and the buttons. The cross over the conversation hides it, and a button in the head brings it back. When the chat has less than 830 px, the conversation goes under a Session button. `parts.rs` has the title, the rows and the box that all these pages are drawn with.

- A plan has its title, its goal, How it looks, How it behaves and Tasks (`plan/mod.rs`), as on the phone. With several features it opens on their list, and each has its own page. With screens of both apps a switch shows those of the Mac or the phone. An older plan's choices stand there as decisions, without their options.
- How it behaves lists what the feature does, every decision with its reason, the note and what stays as it is. The menu of a decision has Change this, which starts your change in the message box, and Copy.
- A task of the plan opens its own page (`plan/task.rs`): its text, its drawings, its subtasks by name, Done when and Starts after. A click on a subtask unfolds what is to be done in it (`subtasks.rs`). The line over its title leads back.
- A click on a drawing makes it large (`large.rs`), with a choice of screen and state in the head. It is the drawing itself, so its steps and choices can be clicked. The right and left arrows, on the keys and in the head, go a step further or back in it and then to the next or previous drawing, and Escape goes back to the page. It covers the conversation, and the field under it sends your change to the chat. Notes pinned on the phone can be removed or sent there, but not added.
- A new check command, and why Build all has to wait, stand whole over the title. Change starts a message about the command.
- A note on a drawing that is not sent holds Build all and Build overnight (`unsentNotes`), also for a plan that starts by itself.
- Build overnight stands beside Build all (`plan/evening.rs`). Its card first asks what `before` holds, one question at a time, and then for the stop time and whether to stop or find more work when all is built, as on the phone. The head has no buttons while the card is open.
- "The plan is ready" in the conversation opens the page. That works only for the chat's newest plan.
- A build with one feature opens on that feature (`feature/mod.rs`): its title and goal, How it looks with the real screens in place of the drawings as they come, a row per task, and How it behaves. Each row has a mark, and a word only when it works, waits for you, is paused or was not built. The rules are those of the phone. A click on a picture makes it large (`large.rs`), and one on a row opens the task.
- A build with several features opens on their list (`feature/list.rs`): its title and goal, then a row per feature with what it is about. A click opens the page of the feature. The recap at the end has a row of its own while it runs.
- A task opens its own page (`feature/task.rs`): its text, its built screens or drawings, the names of its subtasks with how far they are, Done when, which is ticked once the task is done, and Starts after. A fix has the page of the task it mends.
- The conversation at the right then becomes the session of the task's agent (`agent.rs`), also once the task is done, but not before its agent has started. It opens at its newest message, with a choice between agents when it had more than one, and shows the summary and commits at the end. A message there goes to that agent until the task is done, and is the answer when it is blocked. Main session leads back, and Session of this task in the menu opens it again.
- Start this task over and Set this task aside are in the menu of an open task, and both ask first.
- Pause stops the open feature and Resume goes on, also on the page of a task that is not done. The list has neither, but the menu has Resume while the build is paused, and a build that runs by itself through the night has Stop. While a question stands on the page there is no Pause, but the menu still has Pause after this task. The menu also has the history.
- What needs you stands in a card over the title, one question at a time, with how many come after it (`question.rs`): the check command first, then tasks and steps by their place. A click on an answer gives it, with Undo. Something else opens a field for your own words. A failed check has Run it again and Skip. The page of an opened feature or task shows only its own questions. What you wrote for one stays while another is on show, and after Undo.
- A permission shows its whole command with Allow and Deny, and is answered in the chat's `pending`. It leaves the conversation while the page shows it, and the keys that answer a permission do not reach it there. Several questions at once, or one with several answers, stay in the conversation's own card.
- Review opens its own page (`feature/review.rs`): what it does, the integration tests, then each screen with how it stands. A screen opens its task. The rules are those of the phone, and so is what goes back and what Open it tells.
- The page of a task that is fixed says what the review found or what you sent back, with the drawing beside the built screen.
- A finished feature and a finished build keep their page. While the build goes on its agents fix what they find, and nothing asks you about it. What is still wrong at the end has a card per feature after the questions, with Fix it, Leave it and Show (`feature/problem.rs`). Those and the cards of what was not built have the Undo of an answer (`chats.md`), and Build the rest answers all that was not built at once.
- Open it is the main button of a finished feature and a finished build (`feature/open_it.rs`). A build knows no address of the built app, so it says in the place of the conversation what you can do now and how to try it, and for a whole build what is left for you and what was not checked. Copy the summary in the menu copies the same.
- A finished feature or task with a built screen has Send back in the head (`feature/send_back.rs`). Its window asks what is wrong, and with which screen when it has several. At the weekly limit and in a stopped build there is no Send back or Retry.
- Review changes in the menu of a build that ended shows everything since the commit before the first task.
- With two or more builds, or a build and a plan that has not started, the menu has the others. A plan that waits for Build all shows first, unless the build needs you.
- What the build says in the conversation, such as a part that is done, is a line with its time that opens the feature or the task (`lines.rs`).

A build with a stop time has the same page, with what is in `feature/night/`. The rules are those of the phone, in The night and the morning on the phone (`shared/fixtures/build-night.json`). On the desktop:

- Until when it runs, or why it ended, stands over its title.
- While the night runs, a permission is not in a card on the list, so it stays in the conversation.
- What was not built has a card after the questions (`missing.rs`), on the list, on its feature and on its task.
- Found by itself and The night stand under the features. The search opens a page with its agent's session at the right (`look.rs`).
- A plan the build found has Not now and Go on with it in the head, and a small change that is built has Remove there once the night is over (`found.rs`). Both wait for the morning.

## Plan page on the phone

A chat with a plan or a build on the engine shows its page (`chat/buildpage/`). The header has the folder, or the page the open one was opened from, and the menu. Session in the menu and the box at the foot open the conversation in its place, and Back returns to where you were on the page.

- A plan with several features opens on their list, and each opens its own page (`PlanPartBody`). What was decided stands under the list.
- The foot has only Build overnight and Build all. Why they have to wait stands over them.
- A new check command stands whole under the title, before the plan. Change the check in the menu starts a message about it.
- Build overnight opens a page of its own (`night/NightPanel.kt`). It first asks what `before` holds, one question at a time and each with Undo, and then for the stop time and whether to stop or find more work when all is built. Find more work shows its prompt, which you can change, and what a search always does. The page says when the Mac runs on its battery.
- The plan of a feature has its goal, How it looks, How it behaves and Tasks (`plan/PlanBody.kt`). With screens of both apps a switch shows those of the Mac or the phone. A screen without a drawing shows how it is today, and says so.
- The pictures are swiped sideways, here and on the page of a feature that is built (`plan/Look.kt`, on `PictureRow`). A press opens them large at the same one, over the page.
- How it behaves lists what each part does, every decision with its reason, the note and what stays as it is. A tap on a decision opens the conversation with the start of your change in the box. An older plan's choices stand there as decisions, without their options.
- A task opens its own page (`plan/PlanTask.kt`): its text, its drawings, its subtasks by name, Done when and Starts after. A subtask opens what is to be done in it (`task/Subtasks.kt`).
- Large, a drawing has a choice of state and a box for a change under it. A tap in it presses its choices, such as its steps. A tap anywhere else pins a note, which belongs to the step it was pinned on, and what you type goes to the chat with the notes.
- "The plan is ready" in the conversation opens the page. That works only for the chat's newest plan.

## Running build on the phone

A build with one feature opens on that feature (`chat/buildpage/FeatureBody.kt`). It is the page of its plan, with the tasks first and the built screens in place of the drawings as they come.

- A build with several features opens on their list (`RunningBody.kt`): what the build is for, then a row per feature with what it is about. Its mark and word follow the same rules as a task's, and the word is Building until its check or review runs. It says Fixing while a fix is built, and Fix waiting while the fix waits for another feature.
- A task opens its own page (`TaskBody.kt`): its text, its built screens or drawings, the names of its subtasks with how far they are, Done when, which is ticked once the task is done, and Starts after. The text and Done when come from the build's spec (`what` and `done` of a task, `taskTexts` in `shared/build/taskPart.ts`).
- While the task goes on, the line under its name says how it stands and opens the session of its agent (`AgentBody.kt`), as the box at the foot does. There you write to it and pick an older try. Back leads to the task. The session of a finished task is in the page's menu, and its box writes to the main chat.
- Start this task over and Set this task aside are in the menu of an open task, and both ask first.
- Each task has a mark before its name. Only a task that runs, is paused, needs you, was not built or was left out has a word at its end. A finished task that is built again says Fix waiting until its fix starts, then Fixing. The check and review of the feature are one row after the tasks, Review, until the feature is done. It waits while something is fixed.
- Pause and Resume of the feature are in the menu. Pause also works on a feature that has not started. While a question stands on the page there is no Pause, but the menu still has Pause after this task. The menu also has What happened, the history.
- What needs you stands under the title, one question at a time, with how many come after it (`QuestionPanel.kt`). The same is on the page of its task. A press on an answer gives it, with Undo. Something else opens a field for your own words, which are there again after an Undo. A failed check has Skip and Run it again.
- A permission shows its whole command with Deny and Allow, and is answered in the chat's `pending`. Several questions at once, or one with several answers, stay in the chat's own card at the foot.
- After the build has ended, an open question still stands on this page.

## The night and the morning on the phone

A build with a stop time has the same page, with what is in `chat/buildpage/night/`. What it says of what was not built is checked with `shared/fixtures/build-night.json`, which the desktop reads too.

- One line under its title says until when it runs, or `why` it ended, waits or still goes on.
- While it runs by itself until the stop time, its page shows no card. A question stands on the page of its feature and its task, and the row says Needs you.
- After that, or when nothing can go on, the cards come one at a time (`Cards.kt`): the questions, then what was not built, then what the review could not get fixed. Open it comes once the first two are gone.
- What was not built says why, and from when it can go on. Leave it out takes the feature or the task. The other button starts everything that was not built, so it says Retry only when this is all of it, else Build the rest. At the weekly limit it is not there, and the build's page does not show the card. The row keeps Not built or Left out.
- Found by itself lists what the build added, apart from what you asked for, and the search while it runs. A search opens a page with its prompt, where it looks and what came of it (`LookBody.kt`). It reports only at its end, so while it runs all places say Looking.
- A feature it found says why it was added. Remove takes one that is built out again once the night is over, and its row then says Removed. One that stayed a plan says what it would do and what is not decided (`FoundPlan.kt`). Go on with it hands the plan to the chat, and Not now leaves it out.
- The night lists what happened by the clock, newest first, and a line opens its feature or the search.

## Review and result on the phone

- Review opens its own page (`ReviewBody.kt`): what it does, the integration tests, then each screen: ticked, Sent back, Looking or Not started. The review hands in all screens at its end, so while it runs every screen it has not seen says Looking. It takes no messages, and its session is in the page's menu.
- The page of a task that is fixed says what the review found or what you sent back, with the drawing beside the built screen. A fix has no page of its own, and its box writes to the agent of the fix.
- A finished feature and a finished build keep their page. What is still wrong at the end of the build has a card per feature, with Leave it and Fix it (`ProblemPanel.kt`).
- Open it is the button at the foot. Its page tells what you can do now and how to try it, since a build knows no address of the built app. For a whole build it also has what is left for you and what was not checked (`OpenIt.kt`).
- A finished feature or task with a built screen has Send back at the foot (`SendBack.kt`). Its sheet asks what is wrong, and with which screen when there are several, and keeps what you did not send. At the weekly limit and in a stopped build there is no Send back or Retry.

## A run in its chat

On the phone Run in Chat settings shows a coding job with Stop, its state line and the Now row (`RunNow` in `RunsUi.kt`): the latest status
or round, whichever is newer, with the steps left. A build has its tasks and the chat's menu instead. The chat header reads "Running · 2 agents" while agents run with no turn, as the
desktop's session properties do.

A run needs you while its last round is blocked or a question, or it is paused for your approval, a choice or a look at the design or the built screens, until a later round
or a message from you in that chat (the server decides this, so both clients agree). There is no separate list of runs:
a run shows in its chat, and a Mordin job's failed runs on its job page. On the phone a coding job's run that waits for review
shows a review card above the composer: the last round, branch, size and age, the first 3 changed files with Show all, and
Commit, push and open a PR with Approve (behind a confirm) and a menu with Revise… and Discard.
Nothing is pushed that could not be read. The server names the changes it can't show in `hidden` (`reviewDiff` in
`server/src/workspace/git.ts`): new files after the first 200, files that are not text, and the largest files of a patch over
2 million characters. Those stand first in the card, Approve is not offered, and the server refuses it too.

## The old loop

The code is in one folder, `server/src/session/build/loop/`, which goes once Codex and OpenRouter builds run on the engine (the note on top of `loop/build.ts`
names what goes with it). Its views stay for ended builds: `desktop/app/src/chat/build/` without `page/`, and `chat/work/` on the phone.

A round is the outcome of one turn, its one-line summary and its cost. The prompt tells the agent
to answer first in plain sentences and finish the reply with `ROUND: <done|progress|blocked|question|nothing> <one sentence>`;
the line is read by the server and hidden from the transcript, the chat row and push bodies. The desktop's transcript also hides
the "Task 7: <commits>" lines, and shows the words after `ROUND: done` when the reply says nothing else (`chat/transcript/rows/markers.rs`). A round without the line
counts as progress.

A build runs in a chat of its own (`loop/build.ts`):
a request first gets a spec with a Goal line, and before it a design when a page or a layout changes ([Design step](#design-step)), then each unchecked task runs in a fresh context (`/clear`, then a brief;
the brief waits for the session to change, so a turn that ends before the clear ran, such as a helper reporting back, sends nothing)
that makes the change, tests it with `bun run verify`, commits without pushing, ticks the box and adds to `<slug>.notes.md`.
Before each task the server writes `<slug>.tasks/<N>.md` for it and the other open tasks (`shared/build/taskPart.ts`): the task, the
goal and rules, the requirements it names in brackets, also from the spec's own part files, and the notes that name them. The agent reads that
file in place of the whole spec and notes, and searches those only for what is missing. Without
auto the run pauses for "Build all" after the spec and for you on a blocked task or a failed spec turn; a task sent 3 times in a row with its box still unticked pauses the run for you until Resume (`MAX_SENDS`); with auto that task becomes `[~]` ("skipped: sent 3 times, not done") and the run goes on; the count follows the task's text, so tasks set aside one after another are not counted as one; with auto a blocked task becomes `[~]`
and the run goes on. With until and `find more work` it asks for 1 to 3 more tasks for the goal when the list runs out, until that time or two
searches find nothing. It ends with a final check and a recap at the stop time or when the tasks are done, at 95% weekly usage with the recap alone; Pause
takes effect after the current task. Stop in the chat pauses the build at once, as "Paused by you" (`BuildLoop.pause`), also while it
writes the spec, waits for a retry or a reset, or is in the final check or recap; a spec that waits for Build all keeps waiting.
It stays paused, also after a restart and after messages you send meanwhile, until Resume starts the open step again in a fresh context
and tells the agent you stopped it. Queued messages wait and follow the task sent after Resume. The pause stops the helpers too, and a turn
that a helper's end starts in the paused build is stopped at its first output (the CLI ignores an earlier interrupt).
Stop on the run itself ends the build and stops its helpers and such a turn the same way.
A task stays open while its helpers run (`loop/helpers.ts`): the turn ends, the status says "Waiting for 2 helpers", and no next task,
usage pause or "Pause after this task" takes effect until the last one has ended and the chat has had its turn for it. Claude starts a turn by itself
when a helper ends; when none has started after 5 seconds, the server sends "Helper ended: ...". Helpers with no activity for 8 minutes are stopped,
which wakes the chat too. A turn that failed is told at once, helpers or not.
A typed message pauses it the same way when it starts with the request (`parsePause`): "pause" or "stop", with
"please" or "can you" before it and "it", "this", "the build", "now", "here" or "for now" after it. "after this task" gives the
later pause of the Pause button. The request alone is not sent to the agent. With more text after a full stop, a line break, or a
comma ("Pause the build, what changed?") the build pauses and the agent answers; a bare "Pause, ..." and a "Stop. ..." without "the build"
are ordinary messages, as is any other mention of a pause. A message from you in a blocked or failed build sets it Running at once. A running
build chat with no activity for 8 minutes (`BUILD_STALL_MS`; other chats 10) is stopped and told to retry the step with a
2-minute limit on anything that can hang, and a push says so; a second stall in a row pauses it as "Needs you: the task
stalled twice". A task that fails because the connection, the provider's servers or its capacity failed goes again after 1, 5 and
then 15 minutes (`RETRY_MINUTES`; `passing` on a turn's result, set by each provider); the run says "Retrying at 02:14, connection failed",
a restart keeps the time and the count, queued messages stay behind the retry, and a message from you starts it at once. A
fourth failure in a row, a lost sign-in or a refused request waits for you. A task that goes again after a failure, a
usage limit, a restart, a stall, a process exit or an unticked box gets a brief that says which (`retryNote`) and asks the agent to look at uncommitted
changes and helper worktrees first; only an unticked box counts towards the 3 sends. Task briefs ask for that time limit too.
After each task and at the end the server removes the worktree and branch of every helper whose commits are on the checkout
(`loop/tidy.ts`). It keeps one with uncommitted files or an unmerged commit, and removes none while a helper runs.
A permission or question waits until you answer it, also in a build started with auto. Nothing is allowed without you.
The server notes the commit a task starts from (`work` on the run). When a box is ticked, the commits made since then are saved with that
task (`proofs`, `loop/proof.ts`); a reply line "Task 7: <commits>" says which belong to which when several were ticked. A tick with no
new commit gets one question: name the commit, say why none was needed, or remove the tick. Then the run goes on. The recap lists the
commits per task and the uncommitted files, which never hold a run.

The final check is one fresh turn (`checkBrief` in `loop/recap.ts`): it runs the command of the spec's line "Final check: `<command>`" and reviews
the diff since the run's first commit (`base`), without changing code. "Final check: skip" leaves it out, for small builds; without the line there is only
the review. The server never runs the command itself. It reads the result from the recorded call (`loop/finalCheck.ts`), also when it ran in the
background; only the command exactly as written counts, since a pipe hides its exit code, else the result is "not checked". A failed command
and findings the reply marks "Finding (serious): ..." become at most 3 new tasks, once per run; past the stop time they stay findings. After those tasks the
command runs once more, without a review or new tasks. Then a build with a design has [Compare](#compare-in-the-loop). The recap always has the parts Done, Skipped, Check, Open findings, Uncommitted files
and Time, filled in by the server (`recapText`) and copied by the agent, which adds what was built and what is left to you. Its first line,
"15 of 17 done, 2 skipped, checks passed", is why the run ended and so the push. A check or recap turn that fails on a lost connection goes again like a task.
 Build all on a spec's Tasks header, Starts: Build on the menu of the model in the phone's box for a new session and the
MCP tool `start_build` (it opens a new chat in the project, linked under the calling chat) start one. `start_build` with a
spec answers "Build not started" and opens no chat when the weekly usage of the build chat's account is at the cap.
Each task brief gives the 5-hour usage, its reset and the points per minute per agent (`burnRate` over the last 15
minutes of usage samples, split over the build chat and the helpers the last brief allowed), and allows 1 helper
when `helperCount` keeps the projected pct at the reset near 90%. `helpers N` (also a field of `start_build`) sets your own number instead,
and `/build helpers N` alone changes it for a running build; it is used until the 5-hour window is at 90%. There are no rounds: the agent keeps
that many helpers running, one Agent subagent per task in its own worktree, cherry-picks each one's commits when it ends and starts the next task at once.
The brief names the tasks to start with and those that share a file or folder on their "Files:" line (`taskFiles`, `openTasks`, `startNow`), which never run
together; a task that names no files is left to the agent's judgment. With 2 or more helpers the agent only hands out, merges and checks; with 1, or when its own
task clashes with every other, it builds its own task. While helpers run the server tells it once to start no more (`helperLimit`) at the usage limits, at the
stop time or after "Pause after this task", and tells it a number you changed. No helpers at 95% weekly usage. A build starts no new task at 95% of the 5-hour window: it pauses and
resumes a minute after the reset.

While a Claude chat still has an open build of the loop, its CLI runs lean (`lean` in `agent/claude/options.ts`, switched in `session.enqueue`): only Bash, Read, Edit, Write, Glob, Grep and Agent, no user or project settings, the repo's AGENTS.md (or CLAUDE.md) appended to the prompt and only `set_status` from Mekk's tools, so each task starts at about 12k tokens instead of 53k.

### Design step

The first turn of a build in the loop lists the screens the request changes in `.mekk/designs/<slug>/screens.json`, each as `new`, `layout` or `small`
(`LIST_SCREENS` in `loop/designBriefs.ts`). `designPath` picks the path: with a new page or layout the turn ends and the run pauses with "Choose how to
start: design first"; else the spec follows in the same turn and the chat says "No design step: only small changes" or "No design step: no screen changes".
You can take another path on the card, also "Start design" while the spec waits for Build all. A missing or broken list is asked for once more, then the
card waits with no path picked. `/build <spec>` skips this; a spec whose line `Design: .mekk/designs/<slug>` names an approved design has it on its run.

The agent draws version 1 of each new or changed screen as `<screen>.v<N>.sketch.json`, and the run pauses with "Look at the design". Every message
is then about the version on show, with the notes pinned on it. A change is made in that version's own file, and only a complete redesign gets the next number. A question,
or "go with the spec", gets an answer and draws nothing: a screen counts as drawn from the first change to its file. A message sent while a turn runs waits for it. Approving is per screen, by button or by typing "approve <screen>", and works for an older version too. It also works while a turn or a compact runs, except on a screen
that turn draws; after the last approval the spec starts once that turn ends; a new or changed version takes the
approval back. When all are approved, the spec is written from those files; the server adds the "Design:" line when the agent left it out, and
each task's own file names the version to build. When the spec changes a screen that has no approved design and is not marked "(small)", the run
waits with the card instead of Build all, unless you chose to go on without a design. Stop pauses a drawing; Resume or a message starts it again with what it was asked.

With auto nothing waits: two versions are drawn, the second after the agent's own check, and the recap has a part "Design not seen by you" with the
screens. A turn that leaves a version out counts as one of the two, so the build goes on without a design that never comes.
A spec that adds a screen goes back to the design once. When the list cannot be read twice, the build writes its spec and the recap says so.

The host keeps what it knows in `state.json` in the design's folder (`loop/design.ts`): the list as it was read, versions, approvals, shown version, unsent
notes and the open turn, so a restart changes nothing. It copies each version to `.kept/`, which the apps are shown while a turn changes it. Only a turn that answers your message and ends well may change a version;
one that any other turn changed or removed is put back, which the chat says.
Files are opened by names the server knows, never through a link and up to 1 MB (`designFiles.ts`). The apps ask for a version as `<screen>.v<N>.html`: the page of its pictures, or the HTML page itself for a version from before sketches. A state of a sketch counts as empty, loading or failed by its name, else by the part it shows (`shared/build/sketchStates.ts`). The picture of a reference is copied into the folder
when it is a PNG, JPEG or WebP inside the project; no other is shown.

`GET /api/build/design?chat=` gives the design of the chat's newest build (`BuildDesign`), `GET /api/build/design/file?chat=&name=` one version or
picture, and `POST /api/build/design?chat=` takes one `DesignAct`: `path`, `show`, `notes` (kept unsent), `send`, `approve`, `accept` or `back`. `design.at` on the run
changes when there is something new to read. `approve_build` approves the newest version of every screen, takes the picked path of the card, or accepts every built screen in Compare.

### Compare in the loop

A build with a design in the loop ends with a turn of its own after the final check and its tasks (phase `compare`, `loop/compare.ts`): a fresh context takes a picture of each
approved screen in each state of its version, light and dark, into `built/` of the design's folder, and writes the differences to `compare.json` (`compareBrief`).
It changes no code. The server removes the old pictures and result first and keeps the new result in `state.json`. A missing, broken or partial result is asked for once
more. A screen without a picture says why, and can still be accepted.

The run then pauses with "Look at the built screens". Each screen waits for "Looks right" (`accept`) or "Send back" (`back`), with a note when it has no
differences. Once every screen has an answer the build goes on: each one sent back becomes a task at the end of the spec with its differences and your note
(`sentBackTask`), and only those screens are compared again. The build ends when all are accepted. The command of the final check runs once
more before the recap when screens went back. Work you send back after the stop time is still built; at 95% weekly usage nothing can go back, and no pictures are taken.

The final check also lists the screens the diff adds or lays out anew ("Screen (new): ..."). One without an approved design, or a new one on a "Screens:" line of the spec, gets pictures of its
filled state, is marked `undesigned` ("Not designed") and waits like the others. Screens you chose to build without a design do not wait: with "Picture at the end"
they get pictures, with no design at all they are left out.

A small change gets pictures too and waits for nobody: the file of the first task that names the screen asks for `<screen>.before.light.png` and `.dark.png` in the design's
folder, taken before its change, and Compare takes the ones from after. A build with only small changes therefore has the turn but no pause.
With auto the differences go back once, the screens are compared again, and the recap lists what is left under "Left from Compare".
A build of a spec without a "Design:" line has no Compare.

### Tasks and steps

`GET /api/chat/build-flow` gives the chat's newest build as lanes (`shared/build/flow.ts`, cases in `build-flow.json`): the
`###` headings under Tasks, with each task merged, being worked on by a live agent, started (marked in progress, but no agent is on it now), built (waits for its test), blocked or waiting. A helper
belongs to the task its description names ("Task 9: ...").

The step of a helper's task comes from what the helper and the main agent do (`loop/taskSteps.ts`), and is saved as `steps` on the run:

- Build: the helper has started. A new helper on the task starts here again.
- Test: the helper changed a file and then ran a test or check, such as `bun run verify`, `gradlew` or `cargo test`. Later edits do not move it back.
- Evaluate: the helper has ended. The task counts as worked on, by the main agent. A helper that failed or was stopped leaves no step.
- Merge: the main agent runs `git cherry-pick` or `git merge` with a commit or worktree that the helper named. A command that names no helper's work
  counts for the only task at Evaluate.

A tick makes the task merged. This step wins over the one in the spec. The task brief still asks the agent to end the spec line with its step,
" (in progress: build)", then test, evaluate and merge, " (in progress: built)", or " (in progress: build, round 2, 2 of 9 failed)", which is what a task
without a helper shows; a step nobody wrote is left out. `specAt` on the run changes when a tool changed the spec or a step changed, so
clients read the flow again without polling. A merged task has its `commits`, or `noCommit` with the reason; the desktop's build list and the phone's build page show them. A new helper count or stop time does not count as your answer to a blocked build.

### Its chat

A build started with `start_build` belongs to the chat that called it. The host keeps the calling chat's session id
with the new build chat and, when the build chat gets its first session id, writes `{ child: { parent, kind, at } }` to
`~/.mekk/spawned.json` (`server/src/agent/spawned.ts`); a session gets one parent at most, a build started
from a build chat gets the parent of that build chat, and builds started any other way record nothing. `/api/sessions` returns it as `spawnedBy` on the build chat's root.

On the phone the tool call shows in the calling chat as a build card (`BuildCard.kt`, `shared/fixtures/build-card.json`): the
spec name, the state (Writing spec, Waiting for approval, Running, Paused, Needs you, Done, Stopped), "Task n of N", the last
round and Open, from `GET /api/chat/spawned`, refreshed when the chat's events change and every 30 s until the build ends. A
card waiting for approval has Build all, a paused or blocked one Resume, and once the run has a spec, Open spec. A
build the chat started is a row of its All work ([chats.md](chats.md#all-work)). The build opens over its chat, on its tasks (below).

On the phone a build's chat has two views, Tasks and Transcript, with two icons beside the title (`chat/work/BuildView.kt`). A build with
tasks, or one whose design waits for you, opens on Tasks from Sessions, a notification, the build card, a link and a restart of the app. Before that it has
only its transcript. A find, a jump to a turn and a sent message go to the transcript, and Back returns to Tasks before it leaves the chat. The line under
the title is "Working · 6 of 12 · 1h 57m" (`buildStand` in `BuildHeadLogic.kt`): Needs you, Working, Pausing, Paused, Failed, Done or Stopped.
Tasks (`BuildTasks.kt`) starts with what needs you: a question with its answers, Build all, Resume, or the card of a waiting design (`BuildTop.kt`,
`chat/design/DesignAsk.kt`). That card has Show design, and Approve when the design has one screen with a version on show that can be approved; it does the
same as Approve on the design's page. With several screens, a choice of path or built screens it only has Show design. What you type in the box meanwhile asks for a change.
A build paused by you or until a set time says so there, with Resume, "Resume now" or "Try now", and an ended one shows its result with Open spec and Read the summary.
The Running line is not on Tasks. Then comes every task being worked on: "Working · 2 of 3 helpers" when you set the number, a row with the latest step and time for the main agent and each helper,
the four steps when one was reported, and tasks nobody is on now ("Helper done, waiting to merge" while the build runs, or built and waiting for its test).
When some of your helpers are free a line says so, with the reason only when the run or the spec gives it (`helpersFree` in `FlowLogic.kt`).
Next is grouped by lane and Done has the newest first; both are folded unless nothing stands above them, and tasks set aside are
between them with the reason. A tap on a finished task shows its result and commits, on a helper's task its agent page, on the main agent's the transcript.
Titles leave out the requirements at their end ("(R1, R3)").
Helpers at the end opens to a number that sends `/build helpers N` a second after your last tap.
The chat's menu has Spec, Design, Find in transcript, Pause after this task or what lets a paused build go on, and Stop build. A paused build without
tasks says why over the box, with Resume.

The desktop app has the "Started from" line and its back arrow, but no build card: open the build chat from the sidebar
and answer there. A build chat has a line above its box, "Build 22 of 35 · Running · <tasks>" or "Build 26 of 35 · Blocked · Task 27: <why>" (whole in a tooltip), with Show and, when the
build waits for you or for a time, its one button (`desktop/app/src/chat/build/`). Show opens the build's list beside the chat if the chat
keeps 480 px, else in its place, and the line shrinks to "Build 22 of 35 · Hide". The list's first line has the
state (Running, Waiting for you, Pausing, Paused, Blocked or Done; `Stand` in `rules.rs`), "22 of 35", the time, Spec, which opens the spec in the editor, and Pause, or Resume once you paused it. The line and the session's properties
say the same state. After Pause all three say "Pausing · 2 tasks finish first" until no task is worked on, then "Paused". A task set aside says "Skipped: needs a sign-in". Under it is what needs you, with the
question or permission to answer; it shows above the box only while the list is closed. Then come all tasks somebody works
on ("Main agent", "Helper 2 · Editing view.rs", "Helper done, waiting to merge"), Next by lane, the tasks set aside and
Done, folded. A task's name shows whole there and in the chat list, without the requirements after it ("(S3, V1)"). A paused, waiting, retrying or finished build says so first, with Build all, Resume, Try now or Review
changes. A click on a task opens it in the same panel: its helper's work with Stop helper, or the commits of a finished one, each opening in Changes. The ···
menu has the number of helpers (None to 5, or one more than you set), sent as `/build helpers N` at once.
The MCP tool `approve_build` works from the calling chat on either client: every paused build it
started resumes, or only the one its `chat` names. Agents call it when you say a waiting build looks good.
