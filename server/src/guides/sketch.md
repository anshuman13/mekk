A sketch is a JSON file that Mekk draws with the real parts of the design system. It sets no colours, sizes or spacing.

- `app`: `desktop` or `phone`.
- `side`: the pages in the menu, each with `name` and `icon`; `on` marks the open one.
- `bar`: the line at the top, with `title` and the buttons in `end`.
- `page`: the parts of the screen, from top to bottom.
- `foot`: the bar at the foot of a window, with `left` and `right`: `{ "left": [{ "label": "main", "icon": "git-branch" }], "right": [{ "label": "Studio", "icon": "vm", "narrow": true }] }`. `narrow` shows only the icon, and `tone` gives a colour. A state can have its own.
- `states`: the same screen when it is empty, loading or failed, each with `name` and its own `page`. Leave out a state that cannot occur.

Parts:

```json
{ "title": { "title": "Travel", "under": "Two trips ahead", "end": [{ "button": { "label": "New trip" } }] } }
{ "text": "Trips from your calendar show up here." }
{ "section": { "title": "Upcoming", "end": [], "body": [{ "text": "Nothing planned" }] } }
{ "list": { "rows": [{ "title": "Oslo", "under": "12 to 14 March", "icon": "briefcase", "end": "2 days", "opens": true }, { "title": "Remind me", "control": { "switch": true } }], "more": "Show 4 more" } }
{ "table": { "columns": ["City", "Nights"], "rows": [["Oslo", "2"]] } }
{ "button": { "label": "Book", "icon": "add", "look": "primary" } }
{ "icon-button": { "label": "More", "icon": "ellipsis" } }
{ "switch": true }
{ "segments": { "of": ["Week", "Month"], "on": 0 } }
{ "tabs": { "of": ["Plan", "Notes"], "on": 0 } }
{ "tag": { "text": "Delayed", "tone": "warn" } }
{ "banner": { "title": "The calendar is not connected", "tone": "warn", "button": "Connect" } }
{ "progress": { "label": "Loading receipts", "done": 0.4 } }
{ "empty": { "icon": "briefcase", "title": "No trips yet", "text": "Add your first trip to plan it here." } }
{ "failed": "The trips did not load." }
{ "loading": 4 }
{ "field": { "label": "Name", "value": "Oslo in March", "help": "Shown in the list" } }
{ "search": "Search trips" }
{ "code": { "text": "-const nights = 1;\n+const nights = 2;", "lang": "diff" } }
{ "row": [{ "button": { "label": "Save", "look": "primary" } }, { "button": { "label": "Cancel" } }] }
{ "card": [{ "text": "Your flight leaves at 09:40." }] }
{ "new": { "name": "Seat map", "what": "The seats of the plane, where you tap the one you want." } }
```

`tick` on a row of a list puts a tick box before it, on or off. `code` is for code, a diff, a log or a terminal; `lang` is a language such as `ts`, or `diff`, and may be left out.

`look` is `plain`, `primary`, `danger` or `quiet`. `off` is for a button that cannot be pressed now. `tone` is `neutral`, `info`, `ok`, `warn` or `err`. Icons are codicons.

Rules:

- Use real looking content, no placeholder text.
- Give the screen one main button.
- Show only what the user has to see or act on now.
- Empty offers the first step. Failed says what went wrong and offers a way out.
- When no part fits, add `new` with a name and one sentence on what it is. The user then has to approve the sketch.

Run `{command} <file>` when you are done. It names what is wrong, or saves a picture of each state in light and dark. Look at the pictures and fix what looks wrong.
