# Sketch a screen

Follow the steps in order. The sketch decides how the screen is built, so a dull sketch gives a dull screen.

## 1. Look

Look at a picture of the screen as it is now, and of the page of the app most like it. Pictures of built screens may be in `.mekk/designs/*/built/`. Else take one the way the project's AGENTS.md says. Read the project's design rules when it has them. A new screen has to look like it belongs beside the old ones.

## 2. Decide

What the user agreed on comes before every rule here. Before you draw, answer these for yourself:

- Who opens this screen, and what do they want to see or do first? That comes first on the page.
- What is it? Pick one shape:
  - **List**: a title with one button, then groups of rows. For many things of one kind.
  - **Board**: columns of cards. For work that moves from one state to the next.
  - **Detail**: the title, one muted line of facts and the main button, then sections. For one thing.
  - **Settings**: groups of rows with the value or a switch at the end.
  - **Dialog**: a title, one question or form, and one main button.
- What can stay off it? Leave out what the user would not miss, such as finished work, explanations and counts nobody acts on.

## 3. Choose the parts

| To show | Take |
| --- | --- |
| Things to open or act on | `list`, with an icon for the state and one fact in `end` |
| Values to compare across three or more columns, on the desktop | `table` |
| Two views of the same thing | `segments` |
| Parts of one page | `tabs` |
| Something wrong that the user can fix | `banner` with a button |
| A setting that is on or off | a row with a `switch` |
| What the thing is, in a few words | `under` of the title |

When none of these fits, look in the index of all parts of the design system, one line each: `{desktop-parts}` for the desktop, `{phone-parts}` for the phone. Open only the pages of the parts you may use. They have a picture, and many say when to use the part and when not to.

A sketch can draw only the parts under "The file". For another one from the index use `new` with its name there, such as `board`, and say in `what` what is in it. Use `new` too for a part nobody has made yet. Do not make do with a list. A board drawn as a list is built as a list.

## 4. Draw

Draw the screen with real looking content first, and check it:

```sh
{command} <file>
```

It names what is wrong, or saves a picture of each state in light and dark and prints where. Add the other states when the first picture is good.

## 5. Judge the picture

Open the picture and look at it as someone who sees the app for the first time. Correct each no and draw again:

- Do you see within a second what the page is for and what to do next?
- Is there one main button, and does it stand by the title or at the end of the form?
- Does one thing stand out? When everything is a box or a list of the same weight, take out boxes, join sections or move details to a page of their own.
- Does every section need its title, and every row its icon, chevron and second line?
- Is each word said once? A state that all rows of a group share belongs in its title. When the groups would have one or two rows each, make one list with the state on the row.
- Does it still work with a long name, one row and fifty rows?
- On the phone: is the first screen the content, with at most two icons and a menu at the top? No table and no menu at the side.
- On the desktop: would it still fit with a chat beside it, which takes a third of the window?
- Beside the picture from step 1: is it the same app?

Then draw the other states. Empty says what will be here and offers the first step. Failed says what went wrong and offers a way out. Leave out a state that cannot occur. Look at these pictures too.

## The file

A sketch is a JSON file that Mekk draws with the real parts of the design system. It sets no colours, sizes or spacing.

- `app`: `desktop` or `phone`.
- `side`: the pages in the menu, each with `name` and `icon`; `on` marks the open one, `count` is what waits there, and `foot` puts it at the bottom. On the phone they are the bar at the bottom. `narrow` beside it shows only the icons.
- `bar`: the line at the top, with `title` and the buttons in `end`. `back` puts a way back before it.
- `page`: the parts of the screen, from top to bottom.
- `foot`: the bar at the foot of a window, with `left` and `right`: `{ "left": [{ "label": "main", "icon": "git-branch" }], "right": [{ "label": "Studio", "icon": "vm", "narrow": true }] }`. `narrow` shows only the icon, and `tone` gives a colour. A state can have its own.
- `states`: the same screen when it is empty, loading or failed, each with `name` and its own `page`. Leave out a state that cannot occur.

The part `title` is for a page without a `bar`, or under one. Its `under` is one muted line below it. It has the size of a page title, so it does not go in a `card`.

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

`tick` on a row of a list puts a tick box before it, on or off. `control` is a `switch` or a `button`. `code` is for code, a diff, a log or a terminal; `lang` is a language such as `ts`, or `diff`, and may be left out.

`look` is `plain`, `primary`, `danger` or `quiet`. `off` is for a button that cannot be pressed now. `tone` is `neutral`, `info`, `ok`, `warn` or `err`. Icons are codicons, and for a state `mark-empty`, `mark-dashed`, `mark-half`, `mark-done`, `mark-failed`, and `hexagon` to `hexagon-done` for a project.
