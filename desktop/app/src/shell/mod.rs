// The one window: single instance, saved frame, theme from the macOS appearance, the quick entry key and the test
// bridge. Views go inside `Shell`.
pub mod away;
pub mod bridge;
pub mod dock;
pub mod frame;
pub mod frames;
pub mod history;
pub mod instance;
pub mod link;
pub mod menubar;
mod quick;
pub mod rail;
mod repeat;
mod root;
mod settle;
mod steps;
pub mod system;
mod tabs;
mod titlebar;
pub(crate) mod update;
pub mod wake;
pub mod words;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui_kit::component::input::Copy;
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;

use crate::chat::{self, Transcript};
use crate::design::Design;
use crate::design::step::ShowChat;
use crate::diff::copy_selected;
use crate::finance::{self, Finance};
use crate::held::Unsaved;
use crate::hub::Hub;
use crate::hub::ask::{Lately, StartSession, Talk};
use crate::hub::board::{self, Board, BuildProject, SearchAll};
use crate::hub::home::{self, Go, Home, NewTask, OpenMeeting, OpenPull, OpenTask, Said, Ticked};
use crate::hub::jobs::{self, Jobs};
use crate::hub::meetings::{self, Meetings};
use crate::hub::memory::{self, Memory, OpenSession};
use crate::hub::search::recent::Recents;
use crate::hub::search::rules::Kind;
use crate::hub::search::{self, HubSearch};
use crate::hub::setup::ShowSettings;
use crate::hub::summary::Summary;
use crate::hub::tasks::{self, Tasks};
use crate::hub::undo::Note;
use crate::hub::wiki::{self, AskChat, OpenMemory, Wiki};
use crate::needs::Needs;
use crate::net::in_flight;
use crate::ops::OpenChat;
use crate::ops::deploy::{AskAgent, Deploy};
use crate::ops::mcp::{self, McpPage};
use crate::ops::pulls::{self, AddToChat, AskReview, NewPull, Pulls, StartChat};
use crate::ops::usage_page::UsagePage;
use crate::page_picture::{self, Taken};
use crate::page_text::PageText;
use crate::palette::{self, Closed, Palette, Run};
use crate::protocol::ClientMessage;
use crate::settings::prefs::{self, Prefs};
use crate::settings::{Leave, LookAgain, Settings, ShowUsage};
use crate::sidebar::{
    self, AllChats, ClickedAgain, ListClicked, OpenSelected, PAGES, Page, RowState, Sidebar, Started,
};
use crate::sketches::{self, Sketches, rules::is_sketch_path};
use crate::store::{Changed, Drafts, Explain, LookAtPage, ShowFile, ShowRange, Stale, Store, UNDO};
use crate::theme::{Colors, Theme, keys, kit, tokens};
use crate::time::now_ms;
use crate::travel::{self, Travel};
use crate::workspace::changes::Leads;
use crate::workspace::editor::{Placed, Shut};
use crate::workspace::files::{Moved, OpenFile, ShowFiles};
use crate::workspace::terminal::Terminal;
use crate::workspace::{Main, Opened, Opening, Pane, Workspace};
use bridge::{Click, Label, Press, Request, Route, Swipe, WindowTo};
use frame::Rect;
use frames::{Cause, Frames};
use history::{Place, Trail};
use quick::QuickEntry;
use root::Root;
use settle::{Seen, Settle};
use titlebar::TitleBar;
use update::restart::{self, Return};
use update::{AppUpdate, Restart};
use words::Hit;

actions!(
    shell,
    [
        FocusComposer,
        GoToFile,
        FindInFiles,
        ReplaceInFiles,
        ShowExplorer,
        ShowChanges,
        FindInChat,
        ToggleTerminal,
        ToggleSidebar,
        OpenPalette,
        OpenSettings,
        NewChat,
        NextChat,
        Back,
        Forward,
        UndoLast,
        NewTab,
        CloseTab,
        CloseOtherTabs,
        ReopenTab,
        NextTab,
        PrevTab,
        HideChat,
        ShowFullChat,
        FloatChat,
        ShowAway,
        TryNow,
        ShowTold,
        Quit
    ]
);

// Types a command into the chat's terminal: a `!` message or a code block's Run button.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = shell, no_json)]
pub struct RunInTerminal {
    pub cmd: String,
}

pub struct Shell {
    store: Entity<Store>,
    titlebar: Entity<TitleBar>,
    sidebar: Entity<Sidebar>,
    update: Entity<AppUpdate>,
    // The chat stands over the page.
    dock: bool,
    linked: bool,
    transcript: Entity<Transcript>,
    workspace: Entity<Workspace>,
    hub: Entity<Hub>,
    // The hub's own, held here so that only a change of it draws the window again.
    unsynced: Option<String>,
    mordins: away::Mordins,
    away_focus: FocusHandle,
    now_on: Option<away::NowOn>,
    // The switch under way is the line's own way back.
    returns: bool,
    needs: Entity<Needs>,
    home: Entity<Home>,
    tasks: Entity<Tasks>,
    meetings: Entity<Meetings>,
    wiki: Entity<Wiki>,
    memory: Entity<Memory>,
    board: Entity<Board>,
    jobs: Entity<Jobs>,
    hub_search: Entity<HubSearch>,
    summary: Entity<Summary>,
    finance: Entity<Finance>,
    travel: Entity<Travel>,
    deploy: Entity<Deploy>,
    pulls: Entity<Pulls>,
    mcp: Entity<McpPage>,
    usage: Entity<UsagePage>,
    settings: Entity<Settings>,
    design: Entity<Design>,
    talk: Entity<Talk>,
    lately: Entity<Lately>,
    sketches: Entity<Sketches>,
    all_chats: Entity<AllChats>,
    palette: Entity<Palette>,
    // What the palette added, until another page shows.
    note: Note,
    note_leaves: Task<()>,
    page: Page,
    adding: bool,
    // The transcript is drawn, as `wake` was told.
    chat_shows: bool,
    // The chat's page shows, and nothing lies over it, as the design beside the chat was told.
    design_shows: (bool, bool),
    // The same for the Board, and for the page of a build.
    board_shows: bool,
    chat_clear: bool,
    focus: FocusHandle,
    drafts: Entity<Drafts>,
    quick: QuickEntry,
    dir: PathBuf,
    save: Option<Task<()>>,
    frames: Frames,
    trail: Trail,
    tabs: tabs::Tabs,
    // The file Back or Forward shows once its chat is here.
    going: Option<Place>,
    // The edge that shows the swipe's arrow: true for back.
    edge: Option<bool>,
    _subs: Vec<Subscription>,
}

fn bindings() -> Vec<KeyBinding> {
    // Inside the window the key works even while another app holds the global one.
    vec![
        KeyBinding::new("cmd-shift-space", FocusComposer, None),
        KeyBinding::new("cmd-p", GoToFile, None),
        KeyBinding::new("cmd-shift-f", FindInFiles, None),
        KeyBinding::new("cmd-shift-h", ReplaceInFiles, None),
        KeyBinding::new("cmd-shift-e", ShowExplorer, None),
        KeyBinding::new("ctrl-shift-g", ShowChanges, None),
        KeyBinding::new("cmd-f", FindInChat, None),
        // On a page whose rows the arrows walk over; the pages with a cursor of their own bind it themselves.
        KeyBinding::new("/", FindInChat, Some("(Rows || Memory) && !Input")),
        // A binding for the whole window outranks an earlier one for a field, so the code editor's comes after it.
        KeyBinding::new("cmd-f", gpui_kit::component::input::Search, Some("CodeEditor > Input")),
        KeyBinding::new("cmd-j", ToggleTerminal, None),
        KeyBinding::new("cmd-b", ToggleSidebar, None),
        KeyBinding::new("cmd-shift-p", OpenPalette, None),
        KeyBinding::new("f1", OpenPalette, None),
        // In the terminal it clears.
        KeyBinding::new("cmd-k", OpenPalette, Some("!Terminal")),
        KeyBinding::new("cmd-n", NewChat, None),
        KeyBinding::new("cmd-shift-n", NextChat, None),
        // They come before the code editor's outdent and indent, which Tab keeps.
        KeyBinding::new("cmd-t", NewTab, None),
        KeyBinding::new("cmd-w", CloseTab, None),
        KeyBinding::new("cmd-alt-w", CloseOtherTabs, None),
        KeyBinding::new("cmd-shift-t", ReopenTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PrevTab, None),
        KeyBinding::new("cmd-[", Back, None),
        KeyBinding::new("cmd-]", Forward, None),
        // A field, the editor and the terminal keep their own.
        KeyBinding::new("cmd-z", UndoLast, Some("!Input && !Terminal")),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-q", Quit, None),
    ]
}

fn menus() -> [Menu; 2] {
    [
        Menu::new("Mekk").items([MenuItem::action("Quit Mekk", Quit)]),
        Menu::new("Go").items([MenuItem::action("Back", Back), MenuItem::action("Forward", Forward)]),
    ]
}

// What moves while you drag the sidebar's edge.
struct SideEdge;

// Opens the window and wires the raise requests, the quick entry key and the bridge to it.
pub fn run(dir: PathBuf, raises: async_channel::Receiver<Option<link::Target>>, cx: &mut App) {
    init(cx);
    wake::init(cx);
    sidebar::init(cx);
    tasks::init(cx);
    meetings::init(cx);
    wiki::init(cx);
    memory::init(cx);
    chat::init(cx);
    board::init(cx);
    jobs::init(cx);
    search::init(cx);
    finance::init(cx);
    travel::init(cx);
    mcp::init(cx);
    crate::ops::deploy::init(cx);
    pulls::init(cx);
    sketches::init(cx);
    crate::design::init(cx);
    crate::settings::init(cx);
    crate::workspace::editor::init(cx);
    crate::workspace::changes::init(cx);
    crate::workspace::files::init(cx);
    home::init(cx);
    cx.bind_keys(bindings());
    cx.set_menus(menus());
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_global(Unsaved::open(&dir));
    let back = restart::take(&dir);
    let show = !system::hidden() && !back.as_ref().is_some_and(|b| b.quiet);
    if back.is_none() {
        menubar::start();
    }
    if let Some(back) = &back {
        cx.set_global(back.clone());
    }
    let prefs = Prefs::load(&dir);
    prefs::apply(prefs, cx);
    Theme::follow(cx.window_appearance(), cx);
    let (quick, presses) = QuickEntry::register();
    let displays: Vec<Rect> = cx
        .primary_display()
        .into_iter()
        .chain(cx.displays())
        .map(|d| rect(d.bounds()))
        .collect();
    let saved = std::fs::read_to_string(dir.join(frame::FILE))
        .ok()
        .and_then(|t| frame::parse(&t));
    let options = WindowOptions {
        window_bounds: frame::place(saved, &displays).map(|f| WindowBounds::Windowed(bounds(f))),
        window_min_size: Some(size(px(frame::MIN_W as f32), px(frame::MIN_H as f32))),
        titlebar: Some(TitlebarOptions {
            title: Some("Mekk".into()),
            appears_transparent: true,
            traffic_light_position: Some(titlebar::LIGHTS),
        }),
        focus: show,
        show: !system::hidden(),
        ..Default::default()
    };
    let opened = open_window(options, cx, move |window, cx| {
        cx.new(|cx| Root::new(quick, dir, window, cx))
    });
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    cx.spawn(async move |cx| {
        while presses.recv().await.is_ok() {
            cx.update(|cx| raise(true, cx));
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let Ok((handle, root)) = opened.await else {
            return;
        };
        if show {
            cx.update(|cx| cx.activate(true));
        }
        // Holds the shell, since a closed window drops its views before the app quits.
        let typed = root.clone();
        cx.update(|cx| {
            cx.on_app_quit(move |cx| {
                let shell = typed.read(cx).shell.clone();
                let held = shell.update(cx, |s, cx| {
                    s.save_typed(cx);
                    s.send_held(cx)
                });
                async move {
                    for answer in held {
                        answer.await;
                    }
                }
            })
            .detach();
        });
        // After a restart for an update the app shows what it showed before.
        if let Some(back) = back {
            cx.update(|cx| {
                let sidebar = root.read(cx).shell.read(cx).sidebar.clone();
                sidebar.update(cx, |b, cx| {
                    if !back.chat.is_empty() {
                        b.open_chat(&back.chat, cx);
                    }
                    if let Some(page) = Page::named(&back.page) {
                        b.open_page(page, cx);
                    }
                });
            });
        }
        // Links that arrive before the window is open wait in the channel.
        let linked = root.clone();
        cx.spawn(async move |cx| {
            while let Ok(asked) = raises.recv().await {
                cx.update(|cx| {
                    raise(false, cx);
                    // A chat of another Mac: that Mac comes in the window first.
                    if let Some(link::Target::Chat { mac, .. }) = &asked {
                        let settings = linked.read(cx).shell.read(cx).settings.clone();
                        let _ = handle.update(cx, |_, window, cx| {
                            settings.update(cx, |s, cx| s.use_mac(mac, window, cx));
                        });
                    }
                });
                cx.update(|cx| {
                    let shell = linked.read(cx).shell.clone();
                    if matches!(asked, Some(link::Target::Go)) {
                        let _ = handle.update(cx, |_, window, cx| shell.update(cx, |s, cx| s.go_through(window, cx)));
                        return;
                    }
                    let sidebar = shell.read(cx).sidebar.clone();
                    let live = matches!(
                        &asked,
                        Some(link::Target::Chat {
                            page: Some(Page::Deploy),
                            ..
                        })
                    );
                    let pull = match &asked {
                        Some(link::Target::Chat { pull, .. }) => *pull,
                        _ => None,
                    };
                    sidebar.update(cx, |b, cx| match asked {
                        Some(link::Target::Chat { id, page, .. }) => {
                            b.open_chat(&id, cx);
                            if let Some(page) = page {
                                b.open_page(page, cx);
                            }
                        }
                        Some(link::Target::Home) => {
                            // One of Home's pages may be open.
                            cx.emit(ClickedAgain);
                            b.open_page(Page::Home, cx);
                        }
                        Some(link::Target::Go) | None => {}
                    });
                    // When the page shows already, what it says of the old chat's project goes at once.
                    if live {
                        let deploy = shell.read(cx).deploy.clone();
                        deploy.update(cx, |d, cx| d.load(cx));
                    }
                    if let Some(number) = pull {
                        let pulls = shell.read(cx).pulls.clone();
                        let _ = handle.update(cx, |_, window, cx| {
                            pulls.update(cx, |p, cx| p.show_pull(number, window, cx));
                        });
                    }
                });
            }
        })
        .detach();
        let requests = bridge::start();
        while let Ok(Request { route, reply }) = requests.recv().await {
            let out = match route {
                Route::Keys(keys) => keys
                    .iter()
                    .try_for_each(|k| press(handle, k, cx))
                    .map(|()| (200, format!("sent {} keys", keys.len()))),
                Route::Settle => settled(&root, handle, cx).await,
                route => handle.update(cx, |_, window, cx| {
                    let shell = root.read(cx).shell.clone();
                    answer(&shell, route, window, cx)
                }),
            };
            let _ = reply.send(out.unwrap_or((500, "window closed".to_string())));
        }
    })
    .detach();
}

// Brings the window to the front; with `focus` the composer takes the keys (the quick entry key).
pub fn raise(focus: bool, cx: &mut App) {
    if system::hidden() {
        return;
    }
    cx.activate(true);
    let Some(handle) = cx.windows().into_iter().next() else {
        return;
    };
    let _ = handle.update(cx, |_, window, cx| {
        window.activate_window();
        if focus {
            window.dispatch_action(Box::new(FocusComposer), cx);
        }
    });
}

impl Shell {
    // What a press on the message of the morning opens.
    pub fn go_through(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |b, cx| b.open_page(Page::Needs, cx));
        self.home.update(cx, |h, cx| h.go(window, cx));
    }

    fn new(store: Entity<Store>, quick: QuickEntry, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sidebar = cx.new(|cx| Sidebar::new(store.clone(), cx));
        let drafts = cx.new(|_| Drafts::open(&dir));
        let needs = cx.new(|cx| Needs::new(store.clone(), sidebar.clone(), cx));
        let transcript = cx.new(|cx| Transcript::new(store.clone(), drafts.clone(), window, cx));
        let build = transcript.read(cx).build();
        let workspace = cx.new(|cx| Workspace::new(store.clone(), dir.clone(), window, cx));
        let rail = cx.new(|cx| rail::Rail::new(store.clone(), sidebar.clone(), build, workspace.clone(), cx));
        transcript.update(cx, |t, _| (t.rail, t.side) = (Some(rail.into()), Some(sidebar.clone())));
        let hub = Hub::open(store.read(cx).api(), dir.clone(), cx);
        let setup = transcript.read(cx).setup.clone();
        let summary = cx.new(|cx| Summary::new(hub.clone(), setup.clone(), cx));
        let (from, lists) = ((hub.clone(), store.clone()), (needs.clone(), setup.clone()));
        let home = cx.new(|cx| Home::new(from, lists, &dir, window, cx));
        transcript.update(cx, |t, cx| t.follow_memory(hub.clone(), cx));
        let recent = cx.new(|_| Recents::open(&dir));
        let tasks = cx.new(|cx| Tasks::new(hub.clone(), recent.clone(), window, cx));
        let meetings = cx.new(|cx| Meetings::new(hub.clone(), &dir, window, cx));
        let wiki = cx.new(|cx| Wiki::new(hub.clone(), window, cx));
        let memory = cx.new(|cx| Memory::new(hub.clone(), window, cx));
        let board = cx.new(|cx| Board::new(hub.clone(), &store, &dir, window, cx));
        let jobs = cx.new(|cx| Jobs::new(hub.clone(), store.clone(), window, cx));
        let hub_search = cx.new(|cx| HubSearch::new(hub.clone(), recent, window, cx));
        let finance = cx.new(|cx| Finance::new(store.read(cx).api(), dir.clone(), window, cx));
        let travel = cx.new(|cx| Travel::new(store.read(cx).api(), window, cx));
        let deploy = cx.new(|cx| Deploy::new(store.read(cx).api(), store.clone(), window, cx));
        let pulls = cx.new(|cx| Pulls::new(store.read(cx).api(), store.clone(), cx));
        let mcp = cx.new(|cx| McpPage::new(store.read(cx).api(), store.clone(), window, cx));
        let usage = cx.new(|cx| UsagePage::new(store.read(cx).api(), cx));
        let settings = cx.new(|cx| Settings::new(store.read(cx).api(), setup.clone(), dir.clone(), window, cx));
        let update = cx.new(AppUpdate::new);
        hub_search.update(cx, |s, _| s.use_sidebar(sidebar.clone()));
        settings.update(cx, |s, cx| s.show_with(hub.clone(), update.clone(), cx));
        sidebar.update(cx, |s, cx| {
            s.settings = Some(settings.clone());
            s.update = Some(update.clone());
            cx.observe(&update, |_, _, cx| cx.notify()).detach();
        });
        let titlebar = cx.new(|_| TitleBar::new());
        let design = cx.new(|cx| Design::new(window, cx));
        let sketches = cx.new(|cx| Sketches::new(store.read(cx).api(), store.clone(), window, cx));
        let all_chats = cx.new(|cx| AllChats::new(sidebar.clone(), window, cx));
        let talk = cx.new(|cx| Talk::new(hub.clone(), drafts.clone(), window, cx));
        let lately = cx.new(|cx| Lately::new(talk.clone(), cx));
        let palette = cx.new(|cx| Palette::new(&dir, window, cx));
        let beside_chat = transcript.read(cx).design.clone();
        let focus = sidebar.read(cx).focus.clone();
        focus.focus(window, cx);
        let (editor, explorer, changes) = {
            let w = workspace.read(cx);
            (w.editor.clone(), w.explorer.clone(), w.changes.clone())
        };
        let named = settings.clone();
        changes.update(cx, |c, cx| {
            c.mac = Box::new(move |cx| named.read(cx).mac_name(cx));
            c.use_setup(&setup, cx);
        });
        // The Mac before this one may have been away.
        cx.set_global(away::Away::No);
        let frames = Frames::default();
        cx.set_global(frames.clone());
        let mut subs = vec![
            cx.subscribe_in(&store, window, |s, _, changed: &Changed, window, cx| {
                s.frames.ask(Cause::Store);
                if changed.link {
                    s.follow_link(window, cx);
                }
                s.trace(window, cx);
            }),
            cx.subscribe_in(&store, window, |s, _, file: &ShowFile, window, cx| {
                s.show_file(file, window, cx)
            }),
            cx.subscribe_in(&store, window, |s, _, told: &Explain, window, cx| {
                s.explain(told, window, cx)
            }),
            cx.subscribe_in(&store, window, |_, _, ask: &LookAtPage, window, cx| {
                let (shell, ask) = (cx.entity(), ask.clone());
                // A picture draws the window, which can't be done while the shell is updated.
                window.defer(cx, move |window, cx| Self::tell_page(&shell, &ask, window, cx));
            }),
            cx.subscribe_in(&store, window, |s, _, range: &ShowRange, window, cx| {
                s.workspace.update(cx, |w, cx| w.show_range(range, window, cx));
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Changes, cx));
            }),
            cx.intercept_keystrokes({
                let frames = frames.clone();
                let mut down = repeat::Down::default();
                move |e, window, cx| {
                    frames.input();
                    if down.stops(e, window, cx) {
                        cx.stop_propagation();
                    }
                }
            }),
            cx.observe_in(&sidebar, window, |s, _, window, cx| {
                s.keep_sidebar(cx);
                s.follow_page(window, cx);
                s.trace(window, cx);
            }),
            cx.subscribe_in(&sidebar, window, |_, _, _: &Started, window, cx| {
                // After the page took the focus.
                cx.defer_in(window, |s, window, cx| {
                    let composer = s.transcript.read(cx).composer.clone();
                    composer.update(cx, |b, cx| b.focus(window, cx));
                });
            }),
            cx.subscribe_in(&sidebar, window, |s, _, ev: &ListClicked, window, cx| {
                s.show_list(ev.0, window, cx)
            }),
            cx.subscribe_in(&titlebar, window, |s, _, ask: &titlebar::Ask, window, cx| match *ask {
                titlebar::Ask::Pick(i) => s.pick_tab(i, window, cx),
                titlebar::Ask::Close(i) => s.close_tab(i, window, cx),
                titlebar::Ask::CloseOthers(i) => s.close_others(i, window, cx),
                titlebar::Ask::CloseAfter(i) => s.close_after(i, window, cx),
                titlebar::Ask::Pin(i) => s.pin_tab(i, cx),
                titlebar::Ask::Copy(i) => s.copy_tab(i, window, cx),
                titlebar::Ask::Recent(i) => s.go_recent(i, window, cx),
            }),
            cx.subscribe_in(&editor, window, |s, _, _: &Placed, window, cx| s.trace(window, cx)),
            cx.subscribe(&explorer, |s, _, ev: &ShowFiles, cx| {
                let mut prefs = Prefs::of(cx).clone();
                match ev.shown.id() {
                    "" => prefs.files_shown.remove(&ev.project),
                    id => prefs.files_shown.insert(ev.project.clone(), id.to_owned()),
                };
                prefs.save(&s.dir);
                prefs::apply(prefs, cx);
            }),
            cx.subscribe(&explorer, |s, _, ev: &Moved, cx| {
                let chat = s.workspace.read(cx).chat().to_owned();
                s.file_moved(&chat, &ev.from, ev.to.as_deref());
            }),
            // The answer marks the place that shows.
            cx.observe(&workspace, |s, workspace, cx| {
                let told = workspace.read(cx).tells();
                s.transcript.update(cx, |t, cx| t.set_told(told, cx));
            }),
            cx.subscribe_in(&workspace, window, |s, _, ev: &Opening, window, cx| {
                // The review shows its files in the tab of the session.
                if s.sidebar.read(cx).page != Page::Review {
                    s.file_opens(&ev.path, ev.apart, window, cx);
                }
            }),
            cx.subscribe_in(&workspace, window, |s, _, shut: &Shut, window, cx| {
                s.file_shut(&shut.0, window, cx);
            }),
            cx.subscribe(&workspace, |s, _, _: &Opened, cx| {
                if !matches!(s.sidebar.read(cx).page, Page::Review | Page::Files | Page::Search) {
                    s.sidebar.update(cx, |b, cx| b.open_page(Page::Files, cx));
                }
            }),
            cx.subscribe_in(&changes, window, |s, _, leads: &Leads, window, cx| {
                s.leave_changes(leads, window, cx)
            }),
            cx.subscribe(&home, |s, _, go: &Go, cx| {
                let page = go.0;
                s.sidebar.update(cx, |b, cx| b.open_page(page, cx));
            }),
            cx.subscribe(&settings, |s, _, go: &Go, cx| {
                let page = go.0;
                s.sidebar.update(cx, |b, cx| b.open_page(page, cx));
            }),
            cx.subscribe_in(&settings, window, |s, _, _: &Leave, window, cx| {
                s.leave_settings(window, cx)
            }),
            cx.subscribe(&settings, |s, _, show: &ShowUsage, cx| {
                s.usage.update(cx, |u, _| u.pick.clone_from(&show.0));
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Usage, cx));
            }),
            cx.subscribe(&settings, |s, _, _: &LookAgain, cx| s.look_again(cx)),
            cx.subscribe_in(&usage, window, |s, _, show: &ShowSettings, window, cx| {
                s.show_settings(show.0, window, cx)
            }),
            cx.subscribe_in(&setup, window, |s, _, show: &ShowSettings, window, cx| {
                s.show_settings(show.0, window, cx)
            }),
            cx.subscribe_in(&store, window, |s, store, _: &Changed, window, cx| {
                let linked = store.read(cx).linked;
                if !std::mem::replace(&mut s.linked, linked) && linked {
                    s.settings.update(cx, |p, cx| p.load_macs(window, cx));
                    s.update.update(cx, |u, cx| u.look(cx));
                }
                s.show_strip(cx);
            }),
            cx.subscribe(&store, |s, _, stale: &Stale, cx| {
                if *stale == Stale::DesktopApp {
                    s.update.update(cx, |u, cx| u.look(cx));
                }
            }),
            cx.observe(&hub, |s, _, cx| s.count_places(cx)),
            cx.observe(&pulls, |s, _, cx| {
                s.count_places(cx);
                if s.page == Page::Home {
                    cx.notify();
                }
            }),
            cx.subscribe(&update, |s, _, ask: &Restart, cx| s.restart(ask.quiet, cx)),
            cx.subscribe_in(&home, window, |s, _, open: &OpenMeeting, window, cx| {
                s.visit_meeting(open, window, cx)
            }),
            cx.subscribe_in(&tasks, window, |s, _, open: &OpenMeeting, window, cx| {
                s.visit_meeting(open, window, cx)
            }),
            cx.subscribe(&tasks, |s, _, open: &OpenSession, cx| {
                s.sidebar.update(cx, |b, cx| b.open_saved(&open.0, cx));
            }),
            // The task stays, with the chat that works on it beside it.
            cx.subscribe_in(&tasks, window, |s, _, ask: &AskChat, window, cx| {
                let sent = s
                    .store
                    .update(cx, |s, cx| s.ask(ask.text.clone(), &ask.profile, None, cx));
                cx.spawn_in(window, async move |this, cx| {
                    let sent = sent.await;
                    let _ = this.update(cx, |s, cx| s.tasks.update(cx, |t, cx| t.asked(sent, cx)));
                })
                .detach();
            }),
            cx.subscribe_in(&meetings, window, |s, _, ask: &meetings::AskMordin, window, cx| {
                s.talk.update(cx, |t, cx| match &ask.profile {
                    Some(profile) => t.ask(&ask.words, profile, cx),
                    None => t.type_words(&ask.words, window, cx),
                });
            }),
            cx.subscribe_in(&meetings, window, |s, _, _: &meetings::StepBack, window, cx| {
                if s.trail.has(true) {
                    s.travel(true, window, cx);
                } else {
                    s.meetings.update(cx, |m, cx| m.back(window, cx));
                }
            }),
            cx.subscribe_in(
                &sketches,
                window,
                |s, _, lead: &sketches::Lead, window, cx| match lead {
                    sketches::Lead::Ask(path) => s.ask_about(path, window, cx),
                    sketches::Lead::File(path) => {
                        let file = OpenFile {
                            path: path.clone(),
                            line: None,
                        };
                        s.workspace.update(cx, |w, cx| w.open(&file, window, cx));
                    }
                    sketches::Lead::Files => s.sidebar.update(cx, |b, cx| b.open_page(Page::Files, cx)),
                },
            ),
            cx.subscribe_in(&sketches, window, |s, _, _: &sketches::StepBack, window, cx| {
                if !s.travel(true, window, cx) {
                    s.sketches.update(cx, |k, cx| k.close(window, cx));
                }
            }),
            cx.subscribe_in(&sidebar, window, |s, _, _: &ClickedAgain, window, cx| {
                // Its tasks are listed again, for the arrow keys too.
                if s.page.has_board() {
                    s.board.update(cx, |b, cx| b.to_top(window, cx));
                }
                if matches!(s.page, Page::Home | Page::Needs) {
                    s.home.update(cx, |h, cx| h.to_top(window, cx));
                }
                if s.page == Page::Tasks {
                    s.tasks.update(cx, |t, cx| t.to_top(window, cx));
                }
                if s.page == Page::Sketches {
                    s.sketches.update(cx, |k, cx| k.close(window, cx));
                }
                if s.page == Page::GitHub {
                    s.pulls.update(cx, |p, cx| p.to_list(window, cx));
                }
            }),
            cx.observe(&home, |s, _, cx| s.count_places(cx)),
            // The window for a new task shows over any page, and what it did where the task was asked for.
            cx.observe(&tasks, |s, tasks, cx| {
                let adding = tasks.read(cx).adding;
                if s.adding || adding {
                    cx.notify();
                }
                if std::mem::replace(&mut s.adding, adding) && !adding && s.page != Page::Tasks {
                    s.note = tasks.update(cx, |t, _| t.take_note());
                }
            }),
            cx.subscribe_in(&home, window, |s, _, open: &OpenPull, window, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::GitHub, cx));
                let (dir, number, merge) = (open.dir.clone(), open.number, open.merge);
                s.pulls.update(cx, |p, cx| p.open_from(&dir, number, merge, window, cx));
            }),
            cx.subscribe_in(&home, window, |s, _, _: &NewTask, window, cx| s.open_add(window, cx)),
            cx.subscribe(&home, |s, _, ticked: &Ticked, cx| {
                s.note.say(ticked.0.said.clone(), ticked.0.changes.clone());
                cx.notify();
            }),
            cx.subscribe(&home, |s, _, said: &Said, cx| {
                s.note.say_back(said.text.clone(), said.back.clone());
                s.close_note_later(cx);
                cx.notify();
            }),
            cx.subscribe_in(&home, window, |s, _, open: &OpenTask, window, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Tasks, cx));
                s.tasks.update(cx, |t, cx| t.open(&open.0, window, cx));
            }),
            cx.subscribe_in(&meetings, window, |s, _, open: &OpenTask, window, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Tasks, cx));
                s.tasks.update(cx, |t, cx| t.open(&open.0, window, cx));
            }),
            cx.subscribe_in(&wiki, window, |s, _, ask: &AskChat, window, cx| {
                s.ask_chat(ask, window, cx, |s, sent, window, cx| {
                    s.wiki.update(cx, |p, cx| p.asked(sent, window, cx));
                });
            }),
            cx.subscribe_in(&wiki, window, |s, _, open: &search::Open, window, cx| {
                s.open_hit(open, window, cx);
            }),
            cx.subscribe_in(&wiki, window, |s, _, open: &OpenMemory, window, cx| {
                s.open_memory(&open.0, window, cx);
            }),
            cx.subscribe_in(&transcript, window, |s, _, open: &OpenMemory, window, cx| {
                s.open_memory(&open.0, window, cx);
            }),
            cx.subscribe(&wiki, |s, _, open: &OpenSession, cx| {
                s.sidebar.update(cx, |b, cx| b.open_saved(&open.0, cx));
            }),
            cx.subscribe(&jobs, |s, _, open: &OpenSession, cx| {
                s.sidebar.update(cx, |b, cx| b.open_saved(&open.0, cx));
            }),
            cx.subscribe_in(&jobs, window, |s, _, open: &search::Open, window, cx| {
                s.open_hit(open, window, cx);
            }),
            cx.subscribe_in(&jobs, window, |s, _, ask: &AskChat, window, cx| {
                s.ask_chat(ask, window, cx, |s, sent, _, cx| s.say_unsent(sent, cx));
            }),
            cx.subscribe(&memory, |s, _, open: &OpenSession, cx| {
                s.sidebar.update(cx, |b, cx| b.open_saved(&open.0, cx));
            }),
            cx.subscribe_in(&board, window, |s, _, build: &BuildProject, window, cx| {
                let composer = s.transcript.read(cx).composer.clone();
                composer.update(cx, |c, cx| c.start_with(build.0.clone(), cx));
                s.sidebar.update(cx, |b, cx| b.new_beside(cx));
                s.focus_composer(&FocusComposer, window, cx);
            }),
            cx.subscribe(&board, |s, _, open: &OpenSession, cx| {
                s.sidebar.update(cx, |b, cx| b.open_saved(&open.0, cx));
            }),
            cx.subscribe(&board, |s, _, go: &Go, cx| {
                let page = go.0;
                s.sidebar.update(cx, |b, cx| b.open_page(page, cx));
            }),
            cx.subscribe_in(&board, window, |s, _, search: &SearchAll, window, cx| {
                s.search_all(search.0.clone(), window, cx);
            }),
            // Past the tasks that were opened from the result, to the results.
            cx.subscribe_in(&board, window, |s, _, _: &board::StepBack, window, cx| {
                while s.travel(true, window, cx) && s.page.has_board() {}
                s.board.update(cx, |b, cx| b.visited(cx));
            }),
            cx.subscribe_in(&talk, window, |s, _, ask: &AskChat, window, cx| {
                s.ask_chat(ask, window, cx, |s, sent, _, cx| s.say_unsent(sent, cx));
            }),
            cx.subscribe_in(&talk, window, |s, _, open: &OpenTask, window, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Tasks, cx));
                s.tasks.update(cx, |t, cx| t.open(&open.0, window, cx));
            }),
            cx.subscribe_in(&talk, window, |s, _, open: &search::Open, window, cx| {
                s.open_hit(open, window, cx);
            }),
            cx.subscribe_in(&talk, window, |s, _, _: &crate::hub::ask::Leave, window, cx| {
                if let Some(focus) = s.page_focus(cx) {
                    focus.focus(window, cx);
                }
            }),
            cx.subscribe(&talk, |s, _, go: &Go, cx| {
                let page = go.0;
                s.sidebar.update(cx, |b, cx| b.open_page(page, cx));
            }),
            cx.subscribe(&talk, |s, _, said: &Said, cx| {
                s.note.say_back(said.text.clone(), said.back.clone());
                cx.notify();
            }),
            cx.subscribe_in(&talk, window, |s, _, start: &StartSession, window, cx| {
                let composer = s.transcript.read(cx).composer.clone();
                composer.update(cx, |c, cx| c.start_with(start.0.clone(), cx));
                s.sidebar.update(cx, |b, cx| b.new_beside(cx));
                s.focus_composer(&FocusComposer, window, cx);
            }),
            cx.subscribe_in(&finance, window, |s, _, ask: &AskChat, window, cx| {
                s.ask_chat(ask, window, cx, |s, sent, window, cx| {
                    s.finance.update(cx, |p, cx| p.asked(sent, window, cx));
                });
            }),
            cx.subscribe_in(&travel, window, |s, _, ask: &AskChat, window, cx| {
                s.ask_chat(ask, window, cx, |s, sent, window, cx| {
                    s.travel.update(cx, |p, cx| p.asked(sent, window, cx));
                });
            }),
            cx.subscribe(&pulls, |s, _, open: &OpenChat, cx| {
                s.sidebar.update(cx, |b, cx| b.open_chat(&open.0, cx));
            }),
            cx.subscribe_in(&pulls, window, |s, _, start: &StartChat, window, cx| {
                s.start_chat(Page::GitHub, start, window, cx);
            }),
            cx.subscribe_in(&pulls, window, |s, _, add: &AddToChat, window, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Chat, cx));
                let composer = s.transcript.read(cx).composer.clone();
                composer.update(cx, |c, cx| c.add(&add.0, window, cx));
                s.focus_composer(&FocusComposer, window, cx);
            }),
            cx.subscribe_in(&pulls, window, |s, _, _: &NewPull, window, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Changes, cx));
                let changes = s.workspace.read(cx).changes.clone();
                changes.update(cx, |c, cx| c.new_pull(window, cx));
            }),
            cx.subscribe(&pulls, |s, _, ask: &AskReview, cx| {
                s.tell_chat(&format!("/code-review {}", ask.0), cx);
            }),
            cx.subscribe_in(&pulls, window, |s, _, leads: &Leads, window, cx| {
                s.leave_changes(leads, window, cx)
            }),
            cx.subscribe_in(&deploy, window, |s, _, start: &StartChat, window, cx| {
                s.start_chat(Page::Deploy, start, window, cx);
            }),
            cx.subscribe(&deploy, |s, _, ask: &AskAgent, cx| s.ask_agent(ask, cx)),
            cx.subscribe(&deploy, |s, _, _: &crate::ops::deploy::ShowFiles, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Files, cx));
            }),
            cx.subscribe(&mcp, |s, _, ask: &AskAgent, cx| s.ask_agent(ask, cx)),
            cx.subscribe_in(&hub_search, window, |s, _, open: &search::Open, window, cx| {
                s.open_hit(open, window, cx);
            }),
            cx.subscribe_in(&tasks, window, |s, _, open: &search::Open, window, cx| {
                s.open_hit(open, window, cx);
            }),
            cx.subscribe_in(&meetings, window, |s, _, open: &search::Open, window, cx| {
                s.open_hit(open, window, cx);
            }),
            cx.subscribe(&summary, |s, _, go: &Go, cx| {
                let page = go.0;
                s.sidebar.update(cx, |b, cx| b.open_page(page, cx));
            }),
            cx.subscribe(&beside_chat, |s, _, _: &ShowChat, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::Chat, cx));
            }),
            cx.subscribe_in(&palette, window, |s, _, run: &Run, window, cx| {
                s.run_command(&run.0, window, cx)
            }),
            cx.subscribe_in(&palette, window, |s, _, _: &Closed, window, cx| {
                let on = s.page == Page::Sketches;
                s.sketches.update(cx, |k, cx| k.set_shown(on, window, cx));
            }),
            // Keys and menu actions follow the focus: with it on nothing no shortcut reaches the shell.
            cx.on_focus_lost(window, |s, window, cx| {
                // A row that opened its item is gone: the page itself hears the arrows and Escape then.
                let to = s.page_focus(cx).filter(|f| f.is_rendered(window));
                let to = to.unwrap_or_else(|| s.focus.clone());
                to.focus(window, cx);
            }),
            cx.observe_window_visibility(window, |_, _, window, cx| wake::window(window, cx)),
            cx.observe_window_activation(window, |_, window, cx| wake::window(window, cx)),
            cx.observe_window_bounds(window, |s, window, cx| s.remember(window, cx)),
            cx.observe_window_appearance(window, |_, window, cx| {
                if Theme::follow(window.appearance(), cx) {
                    Theme::sync_components(window, cx);
                    // Also the views kept from the frame before.
                    window.refresh();
                }
            }),
        ];
        // Each page's own redraws, for the bridge's `frames` and the trail.
        macro_rules! pages {
            ($($page:ident),*) => { $(subs.push(cx.observe_in(&$page, window, |s, _, window, cx| {
                s.frames.ask(Cause::Page);
                s.trace(window, cx);
            }));)* };
        }
        pages!(
            transcript, workspace, home, talk, tasks, meetings, wiki, memory, board, jobs, hub_search, summary,
            finance, travel, deploy, pulls, mcp, usage, settings, design, sketches, all_chats
        );
        subs.push(cx.observe_in(&hub, window, |s, hub, window, cx| {
            let now = &hub.read(cx).unsynced;
            if s.unsynced != *now {
                s.unsynced.clone_from(now);
                s.follow_link(window, cx);
                cx.notify();
            }
        }));
        Theme::sync_components(window, cx);
        wake::window(window, cx);
        wake::showing(Page::Chat, sidebar.read(cx).shown, cx);
        Self {
            titlebar,
            store,
            sidebar,
            update,
            dock: false,
            linked: false,
            transcript,
            workspace,
            hub,
            unsynced: None,
            mordins: away::Mordins::default(),
            away_focus: cx.focus_handle(),
            now_on: None,
            returns: false,
            needs,
            home,
            tasks,
            meetings,
            wiki,
            memory,
            board,
            jobs,
            hub_search,
            summary,
            finance,
            travel,
            deploy,
            pulls,
            mcp,
            usage,
            settings,
            design,
            talk,
            lately,
            sketches,
            all_chats,
            palette,
            note: Note::default(),
            note_leaves: Task::ready(()),
            page: Page::Chat,
            adding: false,
            chat_shows: false,
            design_shows: (false, false),
            board_shows: false,
            chat_clear: false,
            focus: cx.focus_handle(),
            drafts,
            quick,
            dir,
            save: None,
            frames,
            trail: Trail::default(),
            tabs: tabs::Tabs::default(),
            going: None,
            edge: None,
            _subs: subs,
        }
    }

    // The answers that still wait for their Undo go out now.
    fn send_held(&mut self, cx: &mut Context<Self>) -> Vec<Task<()>> {
        self.store.update(cx, |s, cx| s.deliver_all(None, cx))
    }

    // Fields save when they lose the focus, which a quit or another Mac does not wait for.
    fn save_typed(&mut self, cx: &mut Context<Self>) {
        self.keep_seen(cx);
        self.drafts.update(cx, |d, _| d.write());
        self.transcript.update(cx, |t, cx| t.save_place(cx));
        self.hub.update(cx, |h, _| h.quitting = true);
        self.tasks.update(cx, |p, cx| p.save_typed(cx));
        self.meetings.update(cx, |p, cx| p.save_typed(cx));
        self.wiki.update(cx, |p, cx| p.stash(cx));
        self.memory.update(cx, |p, cx| p.stash(cx));
        self.board.update(cx, |p, cx| p.save_typed(cx));
        self.jobs.update(cx, |p, cx| p.save(cx));
        self.travel.update(cx, |p, cx| p.hold_typed(cx));
        self.settings.update(cx, |p, cx| p.hold_label(cx));
    }

    // By itself only while another app is in front and nobody speaks a message. Quitting saves what was typed.
    fn restart(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let speaking = self.transcript.read(cx).composer.read(cx).listening();
        if quiet && (speaking || system::in_front()) {
            return;
        }
        let Some(app) = restart::bundle() else {
            return;
        };
        let back = Return {
            built: self.update.read(cx).built.clone(),
            page: self.page.name().into(),
            chat: self.store.read(cx).chat_id().to_owned(),
            quiet,
        };
        match restart::leave(&self.dir, &back).and_then(|()| restart::reopen_after(&app, quiet)) {
            Ok(()) => cx.quit(),
            Err(e) => log::warn!("restart for an update: {e}"),
        }
    }

    // The Mordin list and the folds of the projects stay as you left them, also after a restart.
    fn keep_sidebar(&self, cx: &mut Context<Self>) {
        let (sidebar, prefs) = (self.sidebar.read(cx), Prefs::of(cx));
        if (prefs.mordin_folded, prefs.sessions_folded) != (sidebar.mordin_folded, sidebar.sessions_folded)
            || prefs.folds != sidebar.folds
        {
            let prefs = Prefs {
                mordin_folded: sidebar.mordin_folded,
                sessions_folded: sidebar.sessions_folded,
                folds: sidebar.folds.clone(),
                ..Prefs::of(cx).clone()
            };
            prefs.save(&self.dir);
            prefs::apply(prefs, cx);
        }
    }

    fn follow_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (page, shown) = {
            let s = self.sidebar.read(cx);
            (s.page, s.shown)
        };
        wake::showing(page, shown, cx);
        let left = std::mem::replace(&mut self.page, page);
        if left == page {
            return;
        }
        self.home.update(cx, |h, cx| h.on_page(page, cx));
        if left == Page::Board {
            self.board.update(cx, |b, cx| b.left(window, cx));
        }
        self.now_on = None;
        self.note.clear();
        if left == Page::Tasks && self.tasks.update(cx, |t, cx| t.leave_add(cx)) {
            self.note.say_kept();
        }
        // The mic button goes off the screen with the chat, so the microphone closes.
        if !self.chat_in_view() {
            let composer = self.transcript.read(cx).composer.clone();
            composer.update(cx, |c, cx| c.stop_voice(cx));
        }
        let pane = match page {
            Page::Review => Some(Pane::Review),
            Page::Files => Some(Pane::Explorer),
            Page::Search => Some(Pane::Search),
            Page::Changes => Some(Pane::Changes),
            Page::Terminal => Some(Pane::Terminal),
            _ => None,
        };
        if let Some(pane) = pane {
            self.workspace.update(cx, |w, cx| w.show_pane(pane, cx));
        }
        if left == Page::Review && page != Page::Review {
            self.workspace.update(cx, |w, cx| w.leave_told(cx));
        }
        if left == Page::Terminal || page == Page::Terminal {
            let terminal = self.workspace.read(cx).terminal.clone();
            terminal.update(cx, |t, cx| t.set_open(page == Page::Terminal, window, cx));
        }
        if left.is_hub() {
            self.talk.update(cx, |t, cx| t.left(cx));
        }
        if page == Page::Mordin {
            self.talk.update(cx, |t, cx| t.focus_field(window, cx));
        }
        self.load_page(window, cx);
        if page == Page::Chat {
            self.type_in_chat(window, cx);
        }
        if matches!(page, Page::Home | Page::Needs) {
            self.home.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::Review {
            if self.workspace.read(cx).editor.read(cx).shown().is_none() {
                self.workspace.update(cx, |w, cx| w.review(None, None, window, cx));
            }
            self.workspace.read(cx).review_focus(cx).focus(window, cx);
        }
        if page == Page::Search {
            let search = self.workspace.read(cx).search.clone();
            search.update(cx, |s, cx| s.focus(window, cx));
        }
        if page == Page::Changes {
            self.workspace.read(cx).changes_focus(cx).focus(window, cx);
        }
        if page == Page::Tasks {
            self.tasks.read(cx).takes_keys(cx).focus(window, cx);
        }
        if page == Page::Meetings {
            self.meetings.read(cx).takes_keys(cx).focus(window, cx);
        }
        if page == Page::Wiki {
            self.wiki.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::Memory {
            self.memory.update(cx, |m, cx| m.show(window, cx));
        }
        if page.has_board() {
            self.board.update(cx, |b, cx| {
                b.show_projects(page == Page::Projects, window, cx);
                b.focus.focus(window, cx);
            });
        }
        if page == Page::Jobs {
            self.jobs.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::Finance {
            self.finance.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::Travel {
            self.travel.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::Deploy {
            self.deploy.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::GitHub {
            let focus = self.pulls.read(cx).takes_keys();
            focus.focus(window, cx);
        }
        if page == Page::Mcp {
            self.mcp.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::AllChats {
            self.all_chats.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::Usage {
            self.usage.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::Design {
            let focus = self.design.read(cx).focus.clone();
            focus.focus(window, cx);
        }
        if page == Page::Settings {
            self.settings.read(cx).focus.clone().focus(window, cx);
        }
        if page == Page::Away {
            self.away_focus.focus(window, cx);
        }
        if page == Page::Summary {
            let focus = self.summary.read(cx).focus.clone();
            focus.focus(window, cx);
        }
        if page == Page::HubSearch {
            self.hub_search.update(cx, |s, cx| s.focus_field(window, cx));
        }
        // The sketch preview is a native web view over the window: it is hidden while another page shows.
        self.sketches.update(cx, |s, cx| {
            s.set_shown(page == Page::Sketches, window, cx);
            if page == Page::Sketches {
                s.focus.focus(window, cx);
            }
        });
        cx.notify();
    }

    // What the open page reads when it opens.
    fn load_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.page {
            Page::Finance => self.finance.update(cx, |p, cx| p.load(cx)),
            Page::Travel => self.travel.update(cx, |p, cx| p.load(cx)),
            Page::Deploy => self.deploy.update(cx, |p, cx| p.load(cx)),
            Page::Home => self.pulls.update(cx, |p, cx| p.read_list(false, cx)),
            Page::GitHub => self.pulls.update(cx, |p, cx| p.load(false, cx)),
            Page::Mcp => self.mcp.update(cx, |p, cx| p.load(false, cx)),
            Page::Usage => self.usage.update(cx, |p, cx| p.load(cx)),
            Page::Settings => self.settings.update(cx, |p, cx| p.load(window, cx)),
            Page::Away => self.settings.update(cx, |p, cx| p.look_for_macs(true, cx)),
            _ => {}
        }
    }

    // A meeting opened from another page, which Back returns to.
    fn visit_meeting(&mut self, open: &OpenMeeting, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |b, cx| b.open_page(Page::Meetings, cx));
        let view = meetings::View::Meeting(open.0.clone());
        self.meetings.update(cx, |m, cx| {
            m.visiting = true;
            m.go(view, window, cx);
        });
    }

    // Starts an Ask chat and shows it once the server has the question. `done` tells the page it came from, which stays
    // when that failed.
    fn ask_chat(
        &mut self,
        ask: &AskChat,
        window: &mut Window,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Result<(), String>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (text, id) = (ask.text.clone(), ask.id.clone());
        let sent = self.store.update(cx, |s, cx| s.ask(text, &ask.profile, id, cx));
        cx.spawn_in(window, async move |this, cx| {
            let sent = sent.await;
            let _ = this.update_in(cx, |s, window, cx| {
                if sent.is_ok() {
                    s.open_dock(window, cx);
                }
                done(s, sent, window, cx);
            });
        })
        .detach();
    }

    // A new chat with this in its box, asked for on `from`.
    fn start_chat(&mut self, from: Page, start: &StartChat, window: &mut Window, cx: &mut Context<Self>) {
        // It took a while, and the window shows something else by now.
        if self.page != from {
            return;
        }
        if start.changes {
            // A session that is open in the folder shows it, else a new one does.
            let live = &self.store.read(cx).chats.live;
            let open = live.iter().find(|c| c.cwd == start.cwd).map(|c| c.id.clone());
            return self.sidebar.update(cx, |b, cx| {
                match open {
                    Some(id) => b.open_chat(&id, cx),
                    None => b.new_in(&start.cwd, cx),
                }
                b.open_page(Page::Changes, cx);
            });
        }
        self.sidebar.update(cx, |b, cx| b.new_in(&start.cwd, cx));
        let composer = self.transcript.read(cx).composer.clone();
        composer.update(cx, |c, cx| c.start_with(start.text.clone(), cx));
        self.focus_composer(&FocusComposer, window, cx);
    }

    // Sends this to the open chat.
    fn tell_chat(&mut self, text: &str, cx: &mut Context<Self>) {
        let id = uuid::Uuid::new_v4().to_string();
        let running = self.store.read(cx).chats.session.running == Some(true);
        if let Some(msg) = crate::chat::composer::message(text, running, false, id.clone()) {
            self.store.update(cx, |s, cx| s.say(&id, text, msg, cx)).detach();
        }
    }

    fn ask_agent(&mut self, ask: &AskAgent, cx: &mut Context<Self>) {
        self.tell_chat(&ask.0, cx);
        self.sidebar.update(cx, |b, cx| b.open_page(Page::Chat, cx));
    }

    // What a button of Source control's box leads to.
    fn leave_changes(&mut self, leads: &Leads, window: &mut Window, cx: &mut Context<Self>) {
        match leads {
            Leads::Say(text) => self.tell_chat(text, cx),
            Leads::Chat => self.sidebar.update(cx, |b, cx| b.open_page(Page::Chat, cx)),
            Leads::Live => self.sidebar.update(cx, |b, cx| b.open_page(Page::Deploy, cx)),
            Leads::Pull(number) => {
                self.pulls.update(cx, |p, cx| p.show_pull(*number, window, cx));
                self.sidebar.update(cx, |b, cx| b.open_page(Page::GitHub, cx));
            }
            Leads::Files => self.sidebar.update(cx, |b, cx| b.open_page(Page::Files, cx)),
            Leads::Show(path) => {
                self.sidebar.update(cx, |b, cx| b.open_page(Page::Chat, cx));
                let composer = self.transcript.read(cx).composer.clone();
                composer.update(cx, |c, cx| c.add(&format!("The change in {path}:\n\n"), window, cx));
                self.focus_composer(&FocusComposer, window, cx);
            }
            Leads::Ask(path) => self.ask_about(path, window, cx),
            // The workspace shows it.
            Leads::Commit(_) => {}
        }
    }

    // The box of the session with the file in it, as the @ menu puts it there.
    fn ask_about(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != Page::Review {
            self.sidebar.update(cx, |b, cx| b.open_page(Page::Chat, cx));
        }
        let composer = self.transcript.read(cx).composer.clone();
        composer.update(cx, |c, cx| c.add(&format!("@{path} "), window, cx));
        self.focus_composer(&FocusComposer, window, cx);
    }

    // Shows a memory by its row key, or the page for none.
    fn open_memory(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |b, cx| b.open_page(Page::Memory, cx));
        self.memory.update(cx, |m, cx| m.open(k, window, cx));
    }

    fn search_all(&mut self, words: String, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |s, cx| s.open_page(Page::HubSearch, cx));
        self.hub_search.update(cx, |s, cx| s.set_query(words, window, cx));
    }

    // A task of the Board among the results. One that was deleted meanwhile says so, and the results stay.
    fn visit_card(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let from = match self.page {
            Page::HubSearch => "Search",
            Page::Tasks => "Tasks",
            _ => "Back",
        };
        if !self.board.update(cx, |b, cx| b.visit(id, from, window, cx)) {
            self.note.say("This task was deleted", Vec::new());
            self.close_note_later(cx);
            return cx.notify();
        }
        self.sidebar.update(cx, |b, cx| b.open_page(Page::Board, cx));
    }

    // A Search hit opens its page: a task, a meeting, a Library page or a routine.
    fn open_hit(&mut self, open: &search::Open, window: &mut Window, cx: &mut Context<Self>) {
        let k = format!("{}:{}", open.profile, open.id);
        let find = |table: &str, cx: &App| {
            self.hub
                .read(cx)
                .rows(table)
                .iter()
                .find(|r| crate::hub::rows::key(r) == k)
                .cloned()
        };
        if matches!(open.kind, Kind::Meeting | Kind::Decision) && self.page != Page::Meetings {
            self.meetings.update(cx, |m, _| m.visiting = true);
        }
        match open.kind {
            Kind::Session => self.run_command(&open.id, window, cx),
            Kind::Task => {
                self.sidebar.update(cx, |b, cx| b.open_page(Page::Tasks, cx));
                if let Some(r) = find("items", cx) {
                    self.tasks.update(cx, |t, cx| t.open(&r, window, cx));
                }
            }
            Kind::Board => self.visit_card(&open.id, window, cx),
            Kind::Meeting => {
                self.sidebar.update(cx, |b, cx| b.open_page(Page::Meetings, cx));
                let said = open.said.clone();
                self.meetings.update(cx, |m, cx| m.open_at(k, said, window, cx));
            }
            Kind::Decision => {
                self.sidebar.update(cx, |b, cx| b.open_page(Page::Meetings, cx));
                let said = open.said.clone().unwrap_or_default();
                self.meetings.update(cx, |m, cx| m.open_decision(k, said, window, cx));
            }
            Kind::Wiki => {
                self.sidebar.update(cx, |b, cx| b.open_page(Page::Wiki, cx));
                self.wiki.update(cx, |w, cx| w.open(&open.id, window, cx));
            }
            Kind::Memory => self.open_memory(&k, window, cx),
            Kind::Job => {
                self.sidebar.update(cx, |b, cx| b.open_page(Page::Jobs, cx));
                if let Some(j) = find("jobs", cx) {
                    self.jobs.update(cx, |p, cx| p.open_job(&j, window, cx));
                }
            }
        }
    }

    // The chat's agent shows a file: a sketch on the Sketches page, any other in the editor. Beside a page only while the
    // message box has the keys, so a page you work on is never taken away.
    fn show_file(&mut self, file: &ShowFile, window: &mut Window, cx: &mut Context<Self>) {
        let chat = matches!(self.page, Page::Chat | Page::Sketches) || self.page.is_workspace();
        let typing = self.transcript.read(cx).composer.read(cx).has_keys(window, cx);
        if !chat && !(typing && self.chat_in_view()) {
            return;
        }
        if !is_sketch_path(&file.path) {
            let session = matches!(self.page, Page::Chat | Page::Review);
            // What the agent opens stays a card in the session until you press it.
            if session && !file.asked {
                return;
            }
            if session {
                self.close_overlay(window, cx);
                self.sidebar.update(cx, |b, cx| b.open_page(Page::Review, cx));
                let (path, line) = (Some(file.path.as_str()), file.line);
                return self.workspace.update(cx, |w, cx| w.review(path, line, window, cx));
            }
            return self.workspace.update(cx, |w, cx| w.show_file(file, window, cx));
        }
        self.close_overlay(window, cx);
        self.sidebar.update(cx, |b, cx| b.open_page(Page::Sketches, cx));
        self.sketches.update(cx, |k, cx| k.open_path(&file.path, window, cx));
    }

    // The session's places in the code. What it explains by itself shows only when you are in the review.
    fn explain(&mut self, told: &Explain, window: &mut Window, cx: &mut Context<Self>) {
        if told.asked {
            self.close_overlay(window, cx);
            self.sidebar.update(cx, |b, cx| b.open_page(Page::Review, cx));
        } else if self.page != Page::Review {
            return;
        }
        let places = told.places.clone();
        self.workspace
            .update(cx, |w, cx| w.explain(places, told.at, window, cx));
    }

    // The sketch preview covers anything drawn over it, so it hides while the palette shows.
    fn open_palette(&mut self, _: &OpenPalette, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.sketches.update(cx, |k, cx| k.set_shown(false, window, cx));
        let sidebar = self.sidebar.read(cx);
        let mut commands = palette::commands(sidebar.other_projects(cx), sidebar.chat_names(cx));
        commands.extend(palette::hub_commands(self.hub.read(cx)));
        let away = self.hub.read(cx).unsynced.is_some();
        self.palette.update(cx, |p, cx| p.show(commands, away, window, cx));
    }

    // One picker at a time: a shortcut pressed in the palette or the file switcher closes it first.
    fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette.update(cx, |p, cx| p.close(window, cx));
        let switcher = self.workspace.read(cx).switcher.clone();
        switcher.update(cx, |s, cx| s.hide(window, cx));
    }

    fn open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.sidebar.update(cx, |s, cx| s.open_page(Page::Settings, cx));
    }

    // To the page that Settings was opened from.
    fn leave_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.trail.last_but(Page::in_settings).cloned();
        if !last.is_some_and(|place| self.show_place(&place, window, cx)) {
            self.sidebar.update(cx, |s, cx| s.open_page(Page::Home, cx));
        }
    }

    fn show_settings(&mut self, group: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |b, cx| b.open_page(Page::Settings, cx));
        self.settings.update(cx, |p, cx| p.open(group, window, cx));
    }

    fn run_command(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = id.strip_prefix("page:") {
            let page = PAGES
                .iter()
                .map(|p| p.0)
                .find(|p| p.name() == name)
                .unwrap_or(Page::Chat);
            self.sidebar.update(cx, |s, cx| s.open_page(page, cx));
            if matches!(page, Page::Files | Page::Changes) {
                self.show_list(page, window, cx);
            }
        } else if let Some(chat) = id.strip_prefix("chat:") {
            self.sidebar.update(cx, |s, cx| s.open_chat(chat, cx));
            self.type_in_chat(window, cx);
        } else if let Some(session) = id.strip_prefix("saved:") {
            self.sidebar.update(cx, |s, cx| s.open_saved(session, cx));
            self.type_in_chat(window, cx);
        } else if let Some(cwd) = id.strip_prefix(palette::NEW_IN) {
            self.sidebar.update(cx, |s, cx| s.new_in(cwd, cx));
        } else if let Some(text) = id.strip_prefix(palette::EVERYTHING) {
            self.search_all(text.to_owned(), window, cx);
        } else if let Some(text) = id.strip_prefix(palette::ASK) {
            self.sidebar.update(cx, |s, cx| s.open_page(Page::Mordin, cx));
            self.talk.update(cx, |t, cx| t.type_words(text, window, cx));
        } else if let Some(text) = id.strip_prefix(palette::START) {
            self.new_chat(&NewChat, window, cx);
            let composer = self.transcript.read(cx).composer.clone();
            composer.update(cx, |c, cx| c.add(text, window, cx));
        } else if let Some(typed) = id.strip_prefix(palette::ADD) {
            self.add_task(typed, cx);
        } else if let Some(hit) = id.strip_prefix("hit:") {
            let mut parts = hit.splitn(3, ':');
            let kind = parts.next().and_then(Kind::from_name);
            if let (Some(kind), Some(profile), Some(id)) = (kind, parts.next(), parts.next()) {
                let (profile, id) = (profile.to_owned(), id.to_owned());
                let said = None;
                self.open_hit(
                    &search::Open {
                        kind,
                        profile,
                        id,
                        said,
                    },
                    window,
                    cx,
                );
            }
        } else {
            match id {
                "file" => self.go_to_file(&GoToFile, window, cx),
                "findInFiles" => self.find_in_files(&FindInFiles, window, cx),
                "terminal" => self.toggle_terminal(&ToggleTerminal, window, cx),
                "sidebar" => self.toggle_sidebar(&ToggleSidebar, window, cx),
                "composer" => self.focus_composer(&FocusComposer, window, cx),
                "settings" => self.open_settings(&OpenSettings, window, cx),
                "newChat" => self.new_chat(&NewChat, window, cx),
                "nextChat" => self.next_chat(&NextChat, window, cx),
                "addTask" => self.open_add(window, cx),
                "syncHub" => self.hub.update(cx, |h, cx| h.sync(cx)),
                "told" => self.show_told(&ShowTold, window, cx),
                "back" => _ = self.travel(true, window, cx),
                "forward" => _ = self.travel(false, window, cx),
                _ => {}
            }
        }
    }

    // What you told Mordin to bring up, behind Home.
    fn show_told(&mut self, _: &ShowTold, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |s, cx| s.open_page(Page::Home, cx));
        self.home.update(cx, |h, cx| h.show_told(window, cx));
    }

    fn say_unsent(&mut self, sent: Result<(), String>, cx: &mut Context<Self>) {
        if let Err(why) = sent {
            self.note.say(why, Vec::new());
            cx.notify();
        }
    }

    // The window for a new task, over the page that shows.
    fn open_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tasks.update(cx, |t, cx| t.open_add(window, cx));
    }

    // Adds a task and stays on the page, which gets the line with its Undo.
    fn add_task(&mut self, typed: &str, cx: &mut Context<Self>) {
        let deed = self.tasks.read(cx).new_task(typed, cx);
        if self.page == Page::Tasks {
            return self.tasks.update(cx, |t, cx| t.run(deed, cx));
        }
        self.hub.update(cx, |h, cx| h.apply(&deed.changes, cx));
        self.note.say(deed.said, deed.changes);
        cx.notify();
    }

    // `yes` is a press on Undo or Go on.
    fn close_note(&mut self, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.note.close(yes, &self.hub, cx) {
            self.open_add(window, cx);
        }
        cx.notify();
    }

    // An answer or a reply that went out has nothing to undo any more.
    fn close_note_later(&mut self, cx: &mut Context<Self>) {
        let text = self.note.text.clone();
        self.note_leaves = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO).await;
            let _ = this.update(cx, |s, cx| {
                if s.note.text == text {
                    s.note.clear();
                    cx.notify();
                }
            });
        });
    }

    // Does what the Undo on screen does, the window's own before the page's.
    fn undo_last(&mut self, _: &UndoLast, window: &mut Window, cx: &mut Context<Self>) {
        if self.note.can_undo() {
            return self.close_note(true, window, cx);
        }
        match self.page {
            Page::Tasks => self.tasks.update(cx, |p, cx| p.undo_last(cx)),
            Page::Meetings => self.meetings.update(cx, |p, cx| p.undo_last(cx)),
            Page::Wiki => self.wiki.update(cx, |p, cx| p.undo_last(cx)),
            Page::Memory => self.memory.update(cx, |p, cx| p.undo_last(cx)),
            Page::Board | Page::Projects => self.board.update(cx, |p, cx| p.undo_last(cx)),
            Page::Jobs => self.jobs.update(cx, |p, cx| p.undo_last(cx)),
            _ if self.chat_shows => self.transcript.update(cx, |t, cx| t.undo_last(cx)),
            _ => {}
        }
    }

    fn focus_composer(&mut self, _: &FocusComposer, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        // The sidebar may have gone to the chat's page before the window has.
        let page = self.sidebar.read(cx).page;
        if !self.chat_alone() && !matches!(page, Page::Chat | Page::Review) {
            return self.open_chat(window, cx);
        }
        self.transcript.update(cx, |t, cx| t.uncover(cx));
        let composer = self.transcript.read(cx).composer.clone();
        composer.update(cx, |c, cx| c.focus(window, cx));
    }

    fn new_chat(&mut self, _: &NewChat, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |s, cx| s.new_here(cx));
        self.focus_composer(&FocusComposer, window, cx);
    }

    fn next_chat(&mut self, _: &NextChat, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.sidebar.update(cx, |s, cx| s.open_next(cx));
        self.open_selected(&OpenSelected, window, cx);
    }

    // A chat that was opened takes the keys.
    fn type_in_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transcript.update(cx, |t, cx| t.take_keys(window, cx));
    }

    // After the sidebar opened the chat its cursor is on.
    fn open_selected(&mut self, _: &OpenSelected, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.read(cx).page == Page::Chat {
            self.type_in_chat(window, cx);
        }
    }

    // Page Up, Page Down and End for the transcript, when it is what the window shows.
    fn in_chat(&self, cx: &mut Context<Self>, act: impl FnOnce(&mut Transcript, &mut Context<Transcript>)) {
        if self.chat_alone() {
            self.transcript.update(cx, act);
        } else {
            cx.propagate();
        }
    }

    // The editor's own ⌘F comes first when it has the keys, and the chat's beside a page when they are in the chat.
    fn find_in_chat(&mut self, _: &FindInChat, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        let first = self.chat_alone() || self.page.is_workspace();
        if !first && self.find_on_page(window, cx) {
            return;
        }
        if self.chat_in_view() {
            self.open_chat_find(window, cx);
        } else {
            cx.propagate();
        }
    }

    fn open_chat_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transcript.update(cx, |t, cx| {
            t.uncover(cx);
            t.open_find(window, cx);
        });
    }

    // Puts the focus in the shown page's search; false when it has none.
    fn find_on_page(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // These pages go to the view that has the search first.
        let own: Option<(FocusHandle, Box<dyn Action>)> = match self.page {
            Page::Tasks => Some((self.tasks.read(cx).focus.clone(), Box::new(tasks::SearchTasks))),
            Page::Meetings => Some((self.meetings.read(cx).focus.clone(), Box::new(meetings::SearchMeetings))),
            Page::Board => Some((self.board.read(cx).focus.clone(), Box::new(board::FindTask))),
            Page::Design => Some((self.design.read(cx).focus.clone(), Box::new(crate::design::FocusSearch))),
            _ => None,
        };
        if let Some((page, find)) = own {
            window.defer(cx, move |window, cx| page.dispatch_action(find.as_ref(), window, cx));
            return true;
        }
        if self.page == Page::Memory {
            self.memory.update(cx, |m, cx| m.find(window, cx));
            return true;
        }
        if self.page == Page::Wiki {
            self.wiki.update(cx, |w, cx| w.find(window, cx));
            return true;
        }
        if self.page == Page::AllChats {
            self.all_chats.update(cx, |p, cx| p.seek(window, cx));
            return true;
        }
        let field = match self.page {
            Page::HubSearch => self.hub_search.read(cx).field.clone(),
            Page::Finance => self.finance.read(cx).search_field(),
            Page::Mcp => self.mcp.read(cx).query.clone(),
            Page::Sketches => self.sketches.read(cx).query.clone(),
            Page::Settings | Page::Usage => self.settings.read(cx).find.clone(),
            _ => return false,
        };
        keys::find(&field, window, cx)
    }

    // What hears the keys on a page of rows; none on the chat.
    fn page_focus(&self, cx: &App) -> Option<FocusHandle> {
        let focus = match self.page {
            Page::Home | Page::Needs => &self.home.read(cx).focus,
            Page::Mordin => &self.talk.read(cx).focus,
            Page::Tasks => return Some(self.tasks.read(cx).takes_keys(cx)),
            Page::Meetings => return Some(self.meetings.read(cx).takes_keys(cx)),
            Page::Wiki => &self.wiki.read(cx).focus,
            Page::Memory => return Some(self.memory.read(cx).takes_keys()),
            Page::Board | Page::Projects => &self.board.read(cx).focus,
            Page::Jobs => &self.jobs.read(cx).focus,
            Page::HubSearch => &self.hub_search.read(cx).focus,
            Page::Summary => &self.summary.read(cx).focus,
            Page::Finance => &self.finance.read(cx).focus,
            Page::Travel => &self.travel.read(cx).focus,
            Page::Deploy => &self.deploy.read(cx).focus,
            Page::GitHub => return Some(self.pulls.read(cx).takes_keys()),
            Page::Mcp => &self.mcp.read(cx).focus,
            Page::Usage => &self.usage.read(cx).focus,
            Page::Settings => &self.settings.read(cx).focus,
            Page::Away => &self.away_focus,
            Page::Design => &self.design.read(cx).focus,
            Page::Sketches => &self.sketches.read(cx).focus,
            Page::AllChats => &self.all_chats.read(cx).focus,
            Page::Changes => &self.workspace.read(cx).changes.read(cx).focus,
            Page::Terminal => &self.workspace.read(cx).terminal.read(cx).body,
            Page::Review | Page::Files => &self.workspace.read(cx).explorer.read(cx).focus,
            Page::Search => return Some(self.workspace.read(cx).search.read(cx).field(cx)),
            Page::Chat => return None,
        };
        Some(focus.clone())
    }

    // What a chat reads of the page in the middle pane.
    fn page_text(&self, cx: &App) -> PageText {
        match self.page {
            Page::Home | Page::Needs => self.home.read(cx).page_text(cx),
            Page::Mordin => self.talk.read(cx).page_text(cx),
            Page::Tasks => self.tasks.read(cx).page_text(cx),
            Page::Meetings => self.meetings.read(cx).page_text(cx),
            Page::Wiki => self.wiki.read(cx).page_text(cx),
            Page::Memory => self.memory.read(cx).page_text(cx),
            Page::Board | Page::Projects => self.board.read(cx).page_text(cx),
            Page::Jobs => self.jobs.read(cx).page_text(cx),
            Page::HubSearch => self.hub_search.read(cx).page_text(cx),
            Page::Summary => self.summary.read(cx).page_text(cx),
            Page::Finance => self.finance.read(cx).page_text(),
            Page::Travel => self.travel.read(cx).page_text(),
            Page::Deploy => self.deploy.read(cx).page_text(),
            Page::GitHub => self.pulls.read(cx).page_text(),
            Page::Mcp => self.mcp.read(cx).page_text(cx),
            Page::Usage => self.usage.read(cx).page_text(),
            Page::Settings => self.settings.read(cx).page_text(cx),
            Page::Away => self.away_text(cx),
            Page::Design => self.design.read(cx).page_text(),
            Page::Sketches => self.sketches.read(cx).page_text(cx),
            Page::AllChats => self.all_chats.read(cx).page_text(cx),
            Page::Review | Page::Files | Page::Search | Page::Changes | Page::Terminal => {
                self.workspace.read(cx).page_text(cx)
            }
            Page::Chat => {
                let build = self.transcript.read(cx).page_text(cx);
                build.unwrap_or_else(|| PageText::new("the chat alone").line("No other page is open beside the chat."))
            }
        }
    }

    // Answers the chat that asks which page is open. One that is no longer shown gets nothing of the page.
    fn told_page(&self, ask: &LookAtPage, cx: &App) -> ClientMessage {
        let store = self.store.read(cx);
        let here = store.chat_id() == ask.chat && store.chats.settled;
        let page = here.then(|| self.page_text(cx));
        ClientMessage::LookAtPageResult {
            id: ask.id.clone(),
            error: page.is_none().then_some("Mekk shows another chat now"),
            text: page.as_ref().map(|p| p.text.clone()),
            page: page.map(|p| p.name),
            picture: None,
            note: None,
        }
    }

    fn picture(shell: &Entity<Self>, window: &mut Window, cx: &mut App) -> Result<Taken, &'static str> {
        let s = shell.read(cx);
        if s.palette.read(cx).open || s.workspace.read(cx).switcher.read(cx).open {
            return Err("a search lies over the page");
        }
        page_picture::take(window, cx)
    }

    // Without an answer the server says so itself after 5 seconds.
    fn tell_page(shell: &Entity<Self>, ask: &LookAtPage, window: &mut Window, cx: &mut App) {
        let mut msg = shell.read(cx).told_page(ask, cx);
        let store = shell.read(cx).store.clone();
        let mut image = None;
        if let ClientMessage::LookAtPageResult { note, error: None, .. } = &mut msg
            && ask.picture
        {
            match Self::picture(shell, window, cx) {
                Ok(taken) => (image, *note) = (Some(taken.image), taken.note),
                Err(why) => *note = Some(why),
            }
        }
        let Some(image) = image else {
            return store.read(cx).call(msg, cx).detach();
        };
        let made = cx.background_spawn(async move { page_picture::encode(image) });
        cx.spawn(async move |cx| {
            let made = made.await;
            if let ClientMessage::LookAtPageResult { picture, note, .. } = &mut msg {
                if made.is_none() {
                    *note = Some(page_picture::TOO_LARGE);
                }
                *picture = made;
            }
            cx.update(|cx| store.read(cx).call(msg, cx).detach());
        })
        .detach();
    }

    // The chat has the whole page.
    fn chat_alone(&self) -> bool {
        self.page == Page::Chat
    }

    fn chat_in_view(&self) -> bool {
        self.chat_alone() || self.page == Page::Review || self.docked()
    }

    // New sketch: the chat's composer starts the command.
    fn new_sketch(&mut self, _: &sketches::NewSketch, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |s, cx| s.open_page(Page::Chat, cx));
        self.transcript.update(cx, |t, cx| t.uncover(cx));
        let composer = self.transcript.read(cx).composer.clone();
        composer.update(cx, |c, cx| c.start_command("/sketch ", window, cx));
    }

    // ⌘P over Sketches shows the files first: the sketch preview covers anything drawn over it.
    fn go_to_file(&mut self, _: &GoToFile, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        if self.page == Page::Sketches {
            self.sidebar.update(cx, |s, cx| s.open_page(Page::Files, cx));
        }
        self.workspace.update(cx, |w, cx| w.show_switcher(window, cx));
    }

    // The numbers beside Needs you, Tasks and Pull requests: what waits for you, due by the end of today,
    // and those that need you.
    fn count_places(&mut self, cx: &mut Context<Self>) {
        let tasks = tasks::pages::of_today(self.hub.read(cx).rows("items"), now_ms());
        let asked = self.pulls.read(cx).need();
        let needs = self.home.read(cx).count(cx);
        let counts = [
            (Page::Needs.name(), needs),
            (Page::Tasks.name(), tasks),
            (Page::GitHub.name(), asked),
        ]
        .into();
        if self.sidebar.read(cx).counts != counts {
            self.sidebar.update(cx, |s, cx| {
                s.counts = counts;
                cx.notify();
            });
        }
    }

    fn toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |s, cx| s.toggle(cx));
        self.show_strip(cx);
    }

    // The edge between the sidebar at `side` and the page, which you drag. The width is kept when you let go.
    fn side_edge(&self, side: Pixels, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("sidebar-edge")
            .debug_selector(|| "sidebar-edge".into())
            .absolute()
            .top_0()
            .bottom_0()
            .left(side - tokens::SPACE_4)
            .w(tokens::SPACE_8)
            .cursor(CursorStyle::ResizeLeftRight)
            .on_drag(SideEdge, |_, _, _, cx| cx.new(|_| Empty))
            .on_drag_move(cx.listener(|s, e: &DragMoveEvent<SideEdge>, _, cx| {
                s.sidebar.update(cx, |b, cx| b.widen(e.event.position.x, cx));
                s.show_strip(cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| s.keep_width(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, cx| s.keep_width(cx)))
    }

    fn keep_width(&self, cx: &mut Context<Self>) {
        let sidebar_width = f32::from(self.sidebar.read(cx).wide);
        if Prefs::of(cx).sidebar_width != sidebar_width {
            let prefs = Prefs {
                sidebar_width,
                ..Prefs::of(cx).clone()
            };
            prefs.save(&self.dir);
            prefs::apply(prefs, cx);
        }
    }

    // Opens the page of the terminals, or leaves it for the page before.
    fn toggle_terminal(&mut self, _: &ToggleTerminal, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        if self.page != Page::Terminal {
            return self.show_terminal(window, cx).update(cx, |t, cx| t.start(cx));
        }
        let last = self.trail.last_but(|page| page == Page::Terminal).cloned();
        if !last.is_some_and(|place| self.show_place(&place, window, cx)) {
            self.sidebar.update(cx, |s, cx| s.open_page(Page::Chat, cx));
        }
    }

    fn show_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Terminal> {
        self.sidebar.update(cx, |s, cx| s.open_page(Page::Terminal, cx));
        self.follow_page(window, cx);
        self.workspace.read(cx).terminal.clone()
    }

    fn run_in_terminal(&mut self, a: &RunInTerminal, window: &mut Window, cx: &mut Context<Self>) {
        let terminal = self.show_terminal(window, cx);
        terminal.update(cx, |t, cx| t.run(&a.cmd, window, cx));
    }

    fn find_in_files(&mut self, _: &FindInFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.sidebar.update(cx, |s, cx| s.open_page(Page::Search, cx));
        self.workspace.update(cx, |w, cx| w.show_list(cx));
        let search = self.workspace.read(cx).search.clone();
        search.update(cx, |s, cx| s.focus(window, cx));
    }

    fn replace_in_files(&mut self, _: &ReplaceInFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.find_in_files(&FindInFiles, window, cx);
        let search = self.workspace.read(cx).search.clone();
        search.update(cx, |s, cx| s.open_replace(window, cx));
    }

    // From the editor to the tree, where the arrows move and `n` makes a file.
    fn show_explorer(&mut self, _: &ShowExplorer, window: &mut Window, cx: &mut Context<Self>) {
        self.show_list(Page::Files, window, cx);
    }

    // From the editor back to the changed files.
    fn show_changes(&mut self, _: &ShowChanges, window: &mut Window, cx: &mut Context<Self>) {
        self.show_list(Page::Changes, window, cx);
    }

    // Shows the Explorer or Source control and gives its list the keys, also when it shows already.
    fn show_list(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.sidebar.update(cx, |s, cx| s.open_page(page, cx));
        self.workspace.update(cx, |w, cx| w.show_list(cx));
        // The list has to be on the page before it can have the keys.
        self.follow_page(window, cx);
        let workspace = self.workspace.read(cx);
        let focus = if page == Page::Changes {
            workspace.changes.read(cx).focus.clone()
        } else {
            workspace.explorer.read(cx).focus.clone()
        };
        focus.focus(window, cx);
    }

    // Saves the frame half a second after the last move or resize.
    // The origin is the frame's top left and the size the content's, as a new window takes them.
    fn remember(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let WindowBounds::Windowed(b) = window.window_bounds() else {
            return;
        };
        let content = window.viewport_size();
        let path = self.dir.join(frame::FILE);
        let text = frame::render(&rect(Bounds {
            origin: b.origin,
            size: content,
        }));
        self.save = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }));
    }

    fn state(&self, window: &Window, cx: &App) -> serde_json::Value {
        let store = self.store.read(cx);
        let ws = self.workspace.read(cx);
        let switcher = ws.switcher.read(cx);
        let b = rect(window.bounds());
        let mut state = json!({
            "window": { "x": b.x, "y": b.y, "width": b.w, "height": b.h, "active": window.is_window_active(), "visible": window.is_visible() },
            "dark": Theme::of(cx).dark,
            "system": system::desk().map(|d| d.state()),
            "quickEntry": self.quick.failure.as_deref().map_or(json!(true), |e| json!(e)),
            "linked": store.linked,
            "chat": store.chat_id(),
            "events": store.chats.events.len(),
            "lastEventId": store.chats.events.last().and_then(|e| e.id()),
            "earlier": store.chats.earlier,
            "unpaged": store.unpaged(),
            "atLatest": store.chats.at_latest,
            "transcriptRows": self.transcript.read(cx).row_count(),
            "transcriptTop": self.transcript.read(cx).top(cx).map(|(key, offset)| (key, f32::from(offset))),
            "composer": self.transcript.read(cx).composer.read(cx).text(cx),
            "box": self.transcript.read(cx).composer.read(cx).box_state(window, cx),
            "find": self.transcript.read(cx).find_state(cx),
            "line": self.transcript.read(cx).line_state(window),
            "failure": store.failure(),
            "voice": self.transcript.read(cx).composer.read(cx).voice_state(),
            "running": store.chats.session.running == Some(true),
            "pending": store.chats.pending.iter().map(|p| p.id()).collect::<Vec<_>>(),
            "page": self.page.name(),
            "chatAlone": self.chat_alone(),
            "rows": store.chats.rows().map(|c| json!({ "id": c.id, "title": c.title, "state": sidebar::row_state(c).map(RowState::name) })).collect::<Vec<_>>(),
            "sessions": self.sidebar.read(cx).bridge_state(cx),
            "pages": std::iter::once("chat").chain(PAGES.iter().map(|p| p.0.name())).collect::<Vec<_>>(),
            "editor": ws.editor.read(cx).bridge_state(cx),
            "explorerRows": ws.explorer.read(cx).rows.iter().map(|r| &r.path).collect::<Vec<_>>(),
            "switcher": switcher.open.then(|| switcher.shown()),
            "searchHits": ws.search.read(cx).hits.len(),
            "changes": ws.changes.read(cx).bridge_state(cx),
            "history": (ws.main == Main::History).then(|| ws.history.read(cx).bridge_state()),
            "copies": (ws.main == Main::Copies).then(|| ws.copies.read(cx).bridge_state()),
            "terminal": ws.terminal.read(cx).bridge_state(cx),
            "hub": self.hub.read(cx).bridge_state(),
            "home": self.home.read(cx).bridge_state(cx),
            "tasks": self.tasks.read(cx).bridge_state(cx),
            "meetings": self.meetings.read(cx).bridge_state(cx),
            "wiki": self.wiki.read(cx).bridge_state(cx),
            "memory": self.memory.read(cx).bridge_state(cx),
            "board": self.board.read(cx).bridge_state(cx),
            "jobs": self.jobs.read(cx).bridge_state(cx),
            "hubSearch": self.hub_search.read(cx).bridge_state(cx),
            "finance": self.finance.read(cx).bridge_state(),
            "travel": self.travel.read(cx).bridge_state(cx),
            "deploy": self.deploy.read(cx).bridge_state(),
            "pulls": self.pulls.read(cx).bridge_state(),
            "mcp": self.mcp.read(cx).bridge_state(cx),
            "usage": self.usage.read(cx).bridge_state(),
            "settings": self.settings.read(cx).bridge_state(cx),
            "ask": self.talk.read(cx).bridge_state(cx),
        });
        let start = self.transcript.read(cx).start.read(cx);
        state["newChat"] = start.bridge_state(cx);
        state["build"] = self.transcript.read(cx).build_state(cx);
        state["buildPage"] = self.transcript.read(cx).page_state(cx);
        state["buildDesign"] = self.transcript.read(cx).design.read(cx).bridge_state(cx);
        state["needs"] = self.needs.read(cx).bridge_state();
        state["setup"] = self.transcript.read(cx).setup.read(cx).bridge_state();
        state["above"] = self.transcript.read(cx).above_state(cx);
        state["learned"] = self.transcript.read(cx).learned_state(cx);
        state["used"] = self.transcript.read(cx).used_state(cx);
        state["design"] = self.design.read(cx).bridge_state(cx);
        state["summary"] = self.summary.read(cx).bridge_state(cx);
        state["sketches"] = self.sketches.read(cx).bridge_state(cx);
        state["allChats"] = self.all_chats.read(cx).bridge_state(cx);
        state["note"] = json!(self.note.text);
        state["palette"] = self.palette.read(cx).bridge_state(cx);
        state["appUpdate"] = self.update.read(cx).state_json();
        state
    }
}

// Where the command menu and Go to file start.
const OVER_TOP: Pixels = px(64.);

// Their height: `most`, or what a low window has above the footer.
pub fn over_h(most: Pixels, window: &Window) -> Pixels {
    most.min(window.viewport_size().height - OVER_TOP - dock::FOOT_H - tokens::SPACE_8)
}

// Moves the pointer and draws a frame, so the hover is painted before what comes next: menus take the click then, and a
// hidden window draws no frames of its own.
fn move_mouse(x: f32, y: f32, window: &mut Window, cx: &mut App) -> Point<Pixels> {
    let position = point(px(x), px(y));
    window.dispatch_event(
        PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Modifiers::default(),
        }),
        cx,
    );
    window.draw(cx).clear(cx);
    position
}

fn press_mouse(button: MouseButton, position: Point<Pixels>, click_count: usize, window: &mut Window, cx: &mut App) {
    let modifiers = Modifiers::default();
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        }),
        cx,
    );
    window.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count,
        }),
        cx,
    );
}

fn middle(window: &Window) -> (f32, f32) {
    let size = window.viewport_size();
    (f32::from(size.width) / 2., f32::from(size.height) / 2.)
}

// What a trackpad sends for two fingers: Started and Ended without a distance, and the pixels in between.
fn swipe(s: Swipe, window: &mut Window, cx: &mut App) -> (u16, String) {
    const STEPS: u8 = 10;
    const STEP: f32 = 24.;
    let (dx, word) = match s.to {
        NavigationDirection::Back => (STEP, "back"),
        NavigationDirection::Forward => (-STEP, "forward"),
    };
    let (x, y) = s.at.unwrap_or_else(|| middle(window));
    let position = move_mouse(x, y, window, cx);
    let mut send = |touch_phase, dx: f32| {
        window.dispatch_event(
            PlatformInput::Scroll(ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(dx), px(0.))),
                touch_phase,
                ..Default::default()
            }),
            cx,
        );
        window.draw(cx).clear(cx);
    };
    send(TouchPhase::Started, 0.);
    for _ in 0..STEPS {
        send(TouchPhase::Moved, dx);
    }
    send(TouchPhase::Ended, 0.);
    window.refresh();
    (200, format!("swiped {word} at {x} {y}"))
}

// Presses at `from`, moves to `to` in steps with a frame after each, so a drag starts and its targets see it, and lets go.
fn drag(from: Point<Pixels>, to: Point<Pixels>, window: &mut Window, cx: &mut App) {
    const STEPS: u8 = 8;
    let (button, modifiers) = (MouseButton::Left, Modifiers::default());
    move_mouse(from.x.into(), from.y.into(), window, cx);
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            button,
            position: from,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
        cx,
    );
    for step in 1..=STEPS {
        window.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position: from + (to - from) * (f32::from(step) / f32::from(STEPS)),
                pressed_button: Some(button),
                modifiers,
            }),
            cx,
        );
        window.draw(cx).clear(cx);
    }
    window.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            button,
            position: to,
            modifiers,
            click_count: 1,
        }),
        cx,
    );
    window.refresh();
}

fn on_desk(f: impl FnOnce(&system::Desk)) -> (u16, String) {
    match system::desk() {
        Some(desk) => {
            f(&desk);
            (200, "set".to_string())
        }
        None => (409, "only in a test copy (AGENTVIEW_BRIDGE_PORT)".to_string()),
    }
}

// How often a held key repeats before it is let go.
const REPEATS: usize = 5;

// Each key in an update of its own: what it changed, such as the page, is in place before the frame that gives its views
// the focus and before the next key.
fn press(handle: AnyWindowHandle, key: &Press, cx: &mut AsyncApp) -> Result<()> {
    let repeats = if key.held { REPEATS } else { 0 };
    for n in 0..=repeats {
        let moved = handle.update(cx, |_, window, cx| {
            repeat::pretend(n > 0);
            let before = window.focused(cx);
            let keystroke = key.stroke.clone();
            if n == 0 {
                window.dispatch_keystroke(keystroke.clone(), cx);
            } else {
                let again = KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: true,
                    prefer_character_input: false,
                };
                let left = window.dispatch_event(PlatformInput::KeyDown(again), cx).propagate;
                // As on the Mac, a letter that nothing took is typed.
                if left && keystroke.key_char.is_some() {
                    window.dispatch_keystroke(keystroke.clone(), cx);
                }
            }
            repeat::pretend(false);
            // A focused button acts when Space or Enter is let go.
            if n == repeats {
                window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
            }
            window.focused(cx) != before
        })?;
        // What took the keys hears them once it is drawn.
        if moved {
            handle.update(cx, |_, window, cx| window.draw(cx).clear(cx))?;
        }
    }
    Ok(())
}

// Answers once the window is at rest. A hidden window gets no frames from macOS, so each look draws one. It asks the hub
// for its rows first, so a picture shows those of now.
async fn settled(root: &Entity<Root>, handle: AnyWindowHandle, cx: &mut AsyncApp) -> Result<(u16, String)> {
    let start = Instant::now();
    let mut settle = Settle::default();
    handle.update(cx, |_, _, cx| {
        let hub = root.read(cx).shell.read(cx).hub.clone();
        hub.update(cx, |h, cx| h.sync(cx));
    })?;
    loop {
        let seen = handle.update(cx, |_, window, cx| {
            let frame = window.simulate_next_frame(cx) > 0;
            window.draw(cx).clear(cx);
            let shell = root.read(cx).shell.read(cx);
            Seen {
                linked: shell.store.read(cx).linked,
                requests: in_flight() + usize::from(shell.hub.read(cx).syncing),
                frame,
                layout: words::layout(window),
            }
        })?;
        match settle.look(start.elapsed().as_millis() as u64, seen) {
            Some(Ok(said)) => return Ok((200, said)),
            Some(Err(said)) => return Ok((504, said)),
            None => wake::tick(Duration::from_millis(settle::TICK_MS), cx).await,
        }
    }
}

fn open(shell: &Entity<Shell>, id: &str, window: &mut Window, cx: &mut App) -> (u16, String) {
    let page = PAGES.iter().map(|p| p.0).chain([Page::Chat]).find(|p| p.name() == id);
    shell.update(cx, |s, cx| {
        s.close_overlay(window, cx);
        let chat = s.sidebar.read(cx).chat_names(cx).into_iter().find(|c| c.id == id);
        if page.is_none() && chat.is_none() {
            let pages: Vec<&str> = PAGES.iter().map(|p| p.0.name()).collect();
            return (404, format!("no page or chat {id}. Pages: chat, {}", pages.join(", ")));
        }
        s.sidebar.update(cx, |b, cx| match (page, chat) {
            (Some(page), _) => b.open_page(page, cx),
            (None, Some(c)) if c.open => b.open_chat(id, cx),
            (None, _) => b.open_saved(id, cx),
        });
        (200, format!("opened {id}"))
    })
}

fn at_label(shell: &Entity<Shell>, l: &Label, window: &mut Window, cx: &mut App) -> (u16, String) {
    let hit = match words::locate(&l.text, window, cx) {
        Ok(hit) => hit,
        Err(e) => return (404, e),
    };
    let Hit { x, y, what, others } = hit;
    let (right, count) = (l.right, l.count);
    let route = if l.hover {
        Route::Hover(x, y)
    } else {
        Route::Click(Click { x, y, right, count })
    };
    let (status, done) = answer(shell, route, window, cx);
    let more = if others > 0 {
        format!(", the first of {}", others + 1)
    } else {
        String::new()
    };
    (status, format!("{done}: {what}{more}"))
}

// Outside any update of the shell, so the views it reaches can update.
fn answer(shell: &Entity<Shell>, route: Route, window: &mut Window, cx: &mut App) -> (u16, String) {
    match route {
        Route::State => (200, shell.read(cx).state(window, cx).to_string()),
        Route::Read | Route::Inspect if system::desk().is_none() => {
            (409, "only in a test copy (AGENTVIEW_BRIDGE_PORT)".to_owned())
        }
        Route::Read => (200, words::read(window, cx)),
        Route::Inspect => (200, words::inspect(window, cx)),
        Route::Keys(_) | Route::Settle => unreachable!("answered over several frames"),
        Route::Open(id) => open(shell, &id, window, cx),
        Route::Label(l) => at_label(shell, &l, window, cx),
        Route::Theme(theme, look) => {
            let mut p = Prefs::of(cx).clone();
            p.theme = theme.to_owned();
            if let Some(look) = look {
                p.look = look.to_owned();
            }
            prefs::apply(p, cx);
            Theme::follow(window.appearance(), cx);
            Theme::sync_components(window, cx);
            window.refresh();
            (200, format!("theme {}", Prefs::of(cx).theme))
        }
        Route::Sheet(sheet) => match words::sheet::write(&sheet) {
            Ok(()) => (200, "saved".to_string()),
            Err(e) => (500, e.to_string()),
        },
        Route::Click(c) => {
            let button = if c.right { MouseButton::Right } else { MouseButton::Left };
            let position = move_mouse(c.x, c.y, window, cx);
            for n in 1..=c.count {
                press_mouse(button, position, n, window, cx);
            }
            window.refresh();
            (200, format!("clicked {} {}", c.x, c.y))
        }
        Route::Side(to) => {
            let (x, y) = middle(window);
            let position = move_mouse(x, y, window, cx);
            press_mouse(MouseButton::Navigate(to), position, 1, window, cx);
            window.refresh();
            (200, format!("pressed the {to:?} button").to_lowercase())
        }
        Route::Swipe(s) => swipe(s, window, cx),
        Route::Hover(x, y) => {
            move_mouse(x, y, window, cx);
            window.refresh();
            (200, format!("hovered {x} {y}"))
        }
        Route::Scroll([x, y, dy, dx]) => {
            let position = move_mouse(x, y, window, cx);
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position,
                    delta: ScrollDelta::Pixels(point(px(-dx), px(-dy))),
                    ..Default::default()
                }),
                cx,
            );
            window.refresh();
            let sideways = if dx == 0. {
                String::new()
            } else {
                format!(" and {dx} sideways")
            };
            (200, format!("scrolled {dy}{sideways} at {x} {y}"))
        }
        Route::Drag([x1, y1, x2, y2]) => {
            drag(point(px(x1), px(y1)), point(px(x2), px(y2)), window, cx);
            (200, format!("dragged {x1} {y1} to {x2} {y2}"))
        }
        Route::Window(to) => {
            match to {
                WindowTo::Minimise => window.minimize_window(),
                WindowTo::Hide => cx.hide(),
                WindowTo::Size(w, h) => window.resize(size(px(w), px(h))),
                WindowTo::Show => {
                    cx.activate(true);
                    window.activate_window();
                }
            }
            (200, format!("{to:?}").to_lowercase())
        }
        Route::Frames => (200, shell.read(cx).frames.take().to_string()),
        Route::Clipboard(item) => on_desk(|d| d.set_clipboard(item)),
        Route::Pick(paths) => on_desk(|d| d.set_picks(paths)),
        Route::Shot(path) => match {
            // A hidden or occluded window stops drawing, so the last frame can be stale.
            window.draw(cx).clear(cx);
            window.render_to_image()
        }
        .and_then(|img| Ok(img.save(&path)?))
        {
            Ok(()) => (200, "saved".to_string()),
            Err(e) => (500, e.to_string()),
        },
    }
}

impl Shell {
    // Above a page of the hub's rows while the sync fails: they are old, or there are none.
    fn unsynced_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let why = self.unsynced.as_ref()?;
        // The line over the page says that a Mac does not answer.
        self.hub.read(cx).refused()?;
        let what = match self.page {
            // These say it themselves.
            Page::Home | Page::Needs | Page::Mordin | Page::Summary | Page::Memory => return None,
            // The line under a task that was added meanwhile says it.
            Page::Tasks if self.hub.read(cx).holds_new() => return None,
            Page::Tasks => "the tasks",
            Page::Meetings => "the meetings",
            Page::Wiki => "the Library",
            Page::Board => "the board",
            Page::Projects => "the projects",
            Page::Jobs => "the routines",
            Page::HubSearch => "anything to search",
            _ => return None,
        };
        let line = if self.hub.read(cx).unread() {
            format!("Could not load {what}: {why}")
        } else {
            format!("Could not sync, your changes stay on this Mac: {why}")
        };
        let retry = kit::button("hub-retry", "Retry", c)
            .on_click(cx.listener(|s, _, _, cx| s.hub.update(cx, |hub, cx| hub.sync(cx))));
        Some(
            div()
                .flex_none()
                .w_full()
                // The board is as wide as the window.
                .when(!self.page.has_board(), |d| d.max_w(kit::COLUMN_W))
                .mx_auto()
                .px(tokens::SPACE_32)
                .pt(tokens::SPACE_16)
                .child(crate::theme::failed(cx, line, Some(retry), c)),
        )
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Theme::sync_menus(window, cx);
        let c = Theme::of(cx).c;
        let wide = window.viewport_size().width;
        let side = self.sidebar.read(cx).width(wide);
        // The page is a panel with a margin around it.
        let edge = if side == px(0.) { tokens::SPACE_8 } else { px(0.) };
        let room = wide - side - edge - tokens::SPACE_8 - tokens::LINE * 2.;
        let alone = self.chat_alone();
        let left = room;
        let within = self.page.is_hub() && self.page != Page::Mordin;
        let about = self.about(cx);
        let at_home = self.page == Page::Home;
        self.talk
            .update(cx, |t, _| (t.within, t.home, t.about) = (within, at_home, about));
        // On Needs you it stands under the one that shows, beside the list.
        let ask = (within && self.page != Page::Needs).then(|| self.talk.clone());
        let main = match self.page {
            _ if alone => self.transcript.clone().into_any_element(),
            Page::Sketches => self.sketches.clone().into_any_element(),
            Page::AllChats => self.all_chats.clone().into_any_element(),
            Page::Chat => self.transcript.clone().into_any_element(),
            Page::Home | Page::Needs => {
                let ask = (self.page == Page::Needs).then(|| self.talk.clone().into());
                let said = at_home.then(|| self.talk.read(cx).lately_mark(cx)).flatten();
                let said = said.map(|mark| (self.lately.clone().into(), mark));
                let pulls = self.pulls.read(cx).yours();
                self.home
                    .update(cx, |p, _| (p.room, p.ask, p.said, p.pulls) = (left, ask, said, pulls));
                self.home.clone().into_any_element()
            }
            Page::Mordin => self.talk.clone().into_any_element(),
            Page::Tasks => {
                self.tasks.update(cx, |p, _| p.room = left);
                self.tasks.clone().into_any_element()
            }
            Page::Meetings => {
                self.meetings.update(cx, |p, _| p.room = left);
                self.meetings.clone().into_any_element()
            }
            Page::Wiki => {
                self.wiki.update(cx, |p, _| p.room = left);
                self.wiki.clone().into_any_element()
            }
            Page::Memory => {
                self.memory.update(cx, |p, _| p.room = left);
                self.memory.clone().into_any_element()
            }
            Page::Board | Page::Projects => {
                self.board.update(cx, |p, _| p.room = left);
                self.board.clone().into_any_element()
            }
            Page::Jobs => {
                self.jobs.update(cx, |p, _| p.room = left);
                self.jobs.clone().into_any_element()
            }
            Page::HubSearch => self.hub_search.clone().into_any_element(),
            Page::Summary => {
                self.summary.update(cx, |p, _| p.room = left);
                self.summary.clone().into_any_element()
            }
            Page::Finance => self.finance.clone().into_any_element(),
            Page::Travel => self.travel.clone().into_any_element(),
            Page::Deploy => self.deploy.clone().into_any_element(),
            Page::GitHub => self.pulls.clone().into_any_element(),
            Page::Mcp => self.mcp.clone().into_any_element(),
            Page::Usage => self.usage.clone().into_any_element(),
            Page::Settings => self.settings.clone().into_any_element(),
            Page::Design => {
                self.design.update(cx, |p, _| p.room = left);
                self.design.clone().into_any_element()
            }
            Page::Review => self.review_el(room, cx),
            Page::Files | Page::Search | Page::Changes | Page::Terminal => self.workspace.clone().into_any_element(),
            Page::Away => self.away_page(cx),
        };
        let shows = self.chat_in_view();
        if self.chat_shows != shows {
            self.chat_shows = shows;
            cx.defer(move |cx| wake::showing_chat(shows, cx));
        }
        let clear = !self.palette.read(cx).open && !self.workspace.read(cx).switcher.read(cx).open;
        // The page of a build on the engine has the design's place.
        let on_page = self.page == Page::Chat && !self.transcript.read(cx).has_page(cx);
        let design_shows = (on_page, clear);
        if self.design_shows != design_shows {
            self.design_shows = design_shows;
            let design = self.transcript.read(cx).design.clone();
            cx.defer(move |cx| design.update(cx, |d, cx| d.set_shown(design_shows.0, clear, cx)));
        }
        let board_shows = self.page.has_board() && clear;
        if self.board_shows != board_shows {
            self.board_shows = board_shows;
            let board = self.board.clone();
            cx.defer(move |cx| board.update(cx, |b, cx| b.set_shown(board_shows, cx)));
        }
        let chat_clear = shows && clear;
        if self.chat_clear != chat_clear {
            self.chat_clear = chat_clear;
            let chat = self.transcript.clone();
            cx.defer(move |cx| chat.update(cx, |t, cx| t.set_clear(chat_clear, cx)));
        }
        // Only where it shows: a view touched here redraws the window whenever it changes.
        if alone {
            self.transcript
                .update(cx, |t, _| (t.room, t.floats, t.beside) = (room, false, false));
        }
        let new_task = self.tasks.update(cx, |t, cx| t.add_window(cx));
        let over_page = self.dock_el(window, &c, cx);
        let foot = self.foot_el(&c, cx);
        let switcher = self.workspace.read(cx).switcher.clone();
        let shown = if self.palette.read(cx).open {
            Some(self.palette.clone().into_any_element())
        } else {
            switcher.read(cx).open.then(|| switcher.into_any_element())
        };
        let close = cx.listener(|s, yes: &bool, window, cx| s.close_note(*yes, window, cx));
        let note = self.note.el("shell-note", close, &c);
        let dims = self
            .palette
            .read(cx)
            .open
            .then(|| div().absolute().inset_0().bg(c.scrim));
        let overlay = shown.map(|over| {
            div()
                .absolute()
                .top(OVER_TOP)
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(over)
        });
        // Drawn again only when they change themselves.
        let fixed = || StyleRefinement::default().flex_none();
        let content = div()
            .flex()
            .flex_col()
            .size_full()
            .bg(c.surf_chrome)
            .text_color(c.fg)
            .text_size(tokens::TEXT_BODY)
            .relative()
            .on_action(|_: &Copy, window, cx| {
                if !copy_selected(window, cx) {
                    cx.propagate();
                }
            })
            .on_action(cx.listener(Self::focus_composer))
            .on_action(cx.listener(Self::new_sketch))
            .on_action(cx.listener(Self::go_to_file))
            .on_action(cx.listener(Self::find_in_files))
            .on_action(cx.listener(Self::replace_in_files))
            .on_action(cx.listener(Self::show_explorer))
            .on_action(cx.listener(Self::show_changes))
            .on_action(cx.listener(Self::find_in_chat))
            .on_action(cx.listener(|s, _: &chat::PageUp, window, cx| s.in_chat(cx, |t, cx| t.page(true, window, cx))))
            .on_action(
                cx.listener(|s, _: &chat::PageDown, window, cx| s.in_chat(cx, |t, cx| t.page(false, window, cx))),
            )
            .on_action(cx.listener(|s, _: &chat::ToLatest, _, cx| s.in_chat(cx, |t, cx| t.to_latest(cx))))
            .on_action(cx.listener(|s, _: &chat::Allow, _, cx| s.in_chat(cx, |t, cx| t.allow(false, cx))))
            .on_action(cx.listener(|s, _: &chat::AlwaysAllow, _, cx| s.in_chat(cx, |t, cx| t.allow(true, cx))))
            .on_action(cx.listener(|s, _: &chat::Deny, _, cx| s.in_chat(cx, |t, cx| t.refuse(cx))))
            .on_action(cx.listener(Self::toggle_terminal))
            .on_action(cx.listener(Self::toggle_sidebar))
            .on_action(cx.listener(Self::run_in_terminal))
            .on_action(cx.listener(Self::open_palette))
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::new_chat))
            .on_action(cx.listener(Self::next_chat))
            .on_action(cx.listener(Self::open_selected))
            .on_action(cx.listener(Self::undo_last))
            .on_action(cx.listener(Self::on_back))
            .on_action(cx.listener(Self::on_forward))
            .on_action(cx.listener(Self::hide_chat))
            .on_action(cx.listener(Self::show_full_chat))
            .on_action(cx.listener(Self::float_chat))
            .on_action(cx.listener(Self::show_away))
            .on_action(cx.listener(Self::try_now))
            .on_action(cx.listener(Self::show_told))
            .on_action(cx.listener(Self::new_tab))
            .on_action(cx.listener(Self::close_this_tab))
            .on_action(cx.listener(Self::close_other_tabs))
            .on_action(cx.listener(Self::reopen_tab))
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::prev_tab))
            .child(self.gestures(cx))
            // Its own element, so a click beside a control does not take the focus from the page.
            .child(div().absolute().track_focus(&self.focus))
            .child(self.titlebar.clone().cached(fixed().w_full().h(titlebar::H)))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar.clone().cached(fixed().w(side).h_full()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .pl(edge)
                            .children(self.line_el(cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_h_0()
                                    .mr(tokens::SPACE_8)
                                    .when(foot.is_none(), |d| d.mb(tokens::SPACE_8))
                                    .rounded(tokens::R_CARD)
                                    .border_1()
                                    .border_color(c.border)
                                    .bg(c.surf_bg)
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .min_w_0()
                                            .children(self.unsynced_el(&c, cx))
                                            .child(
                                                div()
                                                    .relative()
                                                    .flex_1()
                                                    .min_h_0()
                                                    .child(kit::noted(main, note))
                                                    .children(new_task)
                                                    .children((!alone).then(page_picture::pane).flatten()),
                                            )
                                            .children(ask),
                                    ),
                            )
                            .children(foot),
                    )
                    // Over both, so that it is found on either side of the line.
                    .children((side > px(0.)).then(|| self.side_edge(side, cx))),
            )
            .children(over_page)
            .children(dims)
            .children(overlay)
            .children(self.edge.map(|back| kit::swipe_arrow(back, &c)));
        self.frames.wrap(content)
    }
}

fn rect(b: Bounds<Pixels>) -> Rect {
    Rect {
        x: f64::from(f32::from(b.origin.x)),
        y: f64::from(f32::from(b.origin.y)),
        w: f64::from(f32::from(b.size.width)),
        h: f64::from(f32::from(b.size.height)),
    }
}

fn bounds(f: Rect) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(f.x as f32), px(f.y as f32)),
        size: size(px(f.w as f32), px(f.h as f32)),
    }
}

#[cfg(all(test, target_os = "macos"))]
mod page_picture_tests;
#[cfg(test)]
mod page_text_tests;
#[cfg(test)]
mod redraw_tests;
