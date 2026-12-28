<div align="center">
  <img src="docs/assets/readme-icon.png" alt="Mekk icon" width="76">

  <h1>Mekk</h1>

  <p>One workspace for AI coding agents, on the Mac and the phone.</p>

  <p><sub>Claude Code · Codex · OpenRouter models · Native Mac app in Rust · Native Android app in Kotlin · MIT</sub></p>
</div>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme-build-dark.webp"><img src="docs/assets/readme-build-light.webp" alt="A build in the desktop app: its features and how far each one is, with the session on the right" width="100%"></picture>

| See what needs you | Plan on the Board |
| :---: | :---: |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme-needs-dark.webp"><img src="docs/assets/readme-needs-light.webp" alt="A question from Slack with a reply that is ready to send, on the Mac" width="100%"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme-board-dark.webp"><img src="docs/assets/readme-board-light.webp" alt="The Board on the Mac, with tasks grouped by status" width="100%"></picture> |

| Start your day | Go on with a session | Follow a build |
| :---: | :---: | :---: |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme-phone-home-dark.webp"><img src="docs/assets/readme-phone-home-light.webp" alt="What needs you and the meetings and tasks of today, on the phone" width="260"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme-phone-chat-dark.webp"><img src="docs/assets/readme-phone-chat-light.webp" alt="A session on the phone, with what the agent changed and ran" width="260"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme-phone-build-dark.webp"><img src="docs/assets/readme-phone-build-light.webp" alt="The features of a build on the phone" width="260"></picture> |

## What is it?

Mekk runs coding agents on your own Mac, behind one interface. The desktop app and the phone app show the same sessions, so
you can start work at your desk and answer the agent from anywhere. Mordin, the assistant beside it, keeps your tasks, meetings and notes.

## Features

### Sessions
- **Any agent.** Claude Code, Codex or a model through OpenRouter, in any repo under your workspace folders.
- **Nothing is lost.** Messages you send while the agent works wait their turn, and survive Stop, a failure, a usage limit and a restart.
- **What needs you.** One list of questions, permissions, finished sessions and messages from colleagues. Seen on one device is seen on all.
- **Read before you allow.** Open a whole command, change or plan first, or put the request off until later.
- **Go back.** Search and restore old sessions, return to before any message, or go on from a reply in a new session.
- **Memory.** Rules you state in a session are saved with Undo, shown on their own page and given to every new session.

### Builds
- **From request to commits.** Work an idea out in a session, say yes, and it waits in the Backlog of the Board. Build all builds what is there.
- **One feature at a time.** One agent plans it, one builds it and a fresh one reviews it. Its task on the Board moves along.
- **Sketches first.** New screens are drawn with the real parts of the apps, and the result is compared with the sketch.
- **Made for the night.** A build retries after a lost connection, can work out ideas for the Board in the time that is left, and ends with a check, a review and a recap.

### Workspace
- **Tabs.** Pages and sessions open in tabs, each with its own Back and Forward. ⌘K finds any of them.
- **Code.** An editor with diffs, Source Control and a terminal. Commit, push, review pull requests and send changes to customers, on the Mac and the phone.
- **Undo keeps a copy.** What you undo stays in Kept copies for 7 days, so you can bring it back.
- **Your colours.** Light and dark in black and white, or in another look, such as Linear, from the [Tilework](https://github.com/anshuman13/tilework) design system.
- **Your tools.** Your own Chrome, MCP servers, deploys, usage, sketches, finance and travel.

### Mordin
- **Your day.** Home, Tasks, Meetings, Library, Board, Projects and Routines, filled from Slack, Gmail, the calendar and meeting transcripts.
- **Replies.** Questions from Slack come with a reply you can edit and send. One that a colleague solved closes by itself.
- **In context.** Person pages, and related notes and meetings while you write.
- **Quiet.** Nothing rings at night, and one message in the morning says what waits. Urgent pushes wait during a meeting.

## Getting started

You need a Mac with [Bun](https://bun.sh), and Claude Code or Codex installed. The desktop app also needs Rust.

1. Get the code, install the packages and start the server. This opens a menu bar app that keeps it running on port 7777.

   ```bash
   brew install oven-sh/bun/bun
   git clone https://github.com/anshuman13/mekk.git && cd mekk
   bun install
   scripts/start.sh
   ```

2. Install the desktop app.

   ```bash
   desktop/install.sh
   ```

3. Sign in to Claude or Codex in **Settings**, if you have not already. Home lists what setup still needs.
4. For the phone, connect it with adb and run `bun run native`. Later updates install from the app. See [phone and other Macs](docs/macs.md).

## Good to know

- **Your own logins.** Mekk uses the Claude Code and Codex CLIs you have installed, with their accounts and limits.
- **It keeps the Mac awake** while the menu bar app runs. Quitting that app stops Mekk.
- **Away from home** the phone reaches the Mac over [NetBird](https://netbird.io). There is no hosted version.
- **Restarts are safe.** Running sessions go on when the server restarts.
- **Files.** Settings and logs are in `~/.mekk`. `PROJECT_DIR=/path` sets the folder of the very first session.

## Development

| Command | |
| --- | --- |
| `bun run dev` | The server, restarted when its code changes |
| `bun run app` | Build and open a dev build of the desktop app |
| `bun run native [-- <adb serial>]` | Test, build and install the Android app |
| `bun run verify` | Only the checks the changed files need, in every app |
| `bun run check` | Format, lint, type checks and all TypeScript tests |
| `bun run check:rust` | Format, clippy, tests and licence check of the desktop app |
| `android/check.sh` | Lint, unit tests and release compile of the Android app |
| `bun scripts/shots.ts <screen>` | Pictures of the desktop app in light and dark |
| `bun run bump [minor\|major]` | Print the version both apps show, or raise it |

Rules for working in this repo, for people and agents, are in [AGENTS.md](AGENTS.md).

## Docs

- [Features](docs/features.md): an index of one file per area (layout, editor, Mordin, sessions, models, workspace, runs, tools, keyboard)
- [Integrations](docs/integrations.md): Chrome and MCP servers
- [Phone and other Macs](docs/macs.md), including the [native Android app](docs/macs.md#native-android-app)
- [Assistant plan](docs/assistant.md) and [Mordin wiki and meetings](docs/codex-wiki.md)
- [Architecture](docs/architecture.md), including [providers](docs/architecture.md#providers), and [decisions](docs/decisions.md)
- [Design system](docs/design-system.md) and its [design docs](docs/design/) (principles, layout, patterns, voice)
- [Drift check](docs/drift.md)

## License

[MIT](LICENSE)
