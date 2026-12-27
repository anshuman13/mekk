@file:Suppress("MatchingDeclarationName")

package no.pradhan.agentview.nativeapp.app

import no.pradhan.agentview.nativeapp.app.menu.DEPLOY_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.listRoute
import no.pradhan.agentview.nativeapp.codex.CodexPage.Tasks
import no.pradhan.agentview.nativeapp.codex.needs.BRIEF
import no.pradhan.agentview.nativeapp.codex.needs.NEED_ROUTE

// The two parts of the app, which the switch at the bottom of a phone or the rail of a wide window has.
enum class Part(val label: String) {
    Mordin("Mordin"),
    Code("Code");

    val tabs get() = Tab.entries.filter { it.part == this }
}

// The pages under the header of each part.
enum class Tab(val route: String, val label: String, val part: Part) {
    Codex("assistant", "Today", Part.Mordin),
    Tasks("tasks", "Tasks", Part.Mordin),
    Meetings("meetings", "Meetings", Part.Mordin),
    Board(listRoute("board"), "Board", Part.Mordin),
    Projects(listRoute("projects"), "Projects", Part.Mordin),
    Sessions("sessions", "Sessions", Part.Code),
    Pulls(PULLS_ROUTE, "Pull requests", Part.Code),
    Folders("folders", "Folders", Part.Code)
}

// The conversation with Mordin.
const val TALK_ROUTE = "talk"

// A folder with its sessions, files and changes, by its path.
const val FOLDER_ROUTE = "folder"

// A chat opens over the page it came from.
const val CHAT_ROUTE = "chat"

// The page of a new chat.
const val NEW_ROUTE = "new"

// The page for the server's address.
const val ORIGIN_ROUTE = "origin"

// The pages the shell keeps to a reading width; Mordin caps its own content so its Add task button stays at the
// screen edge.
private val CAPPED_ROUTES =
    setOf("settings", "mcp", "github", "deploy", "travel", "finance", "usage", "memory")

fun cappedRoute(route: String) = route in CAPPED_ROUTES

// The pages with a transcript: a chat, and Sessions where a wide screen has both.
fun showsChat(route: String?, twoPane: Boolean) = route == CHAT_ROUTE || (twoPane && route == Tab.Sessions.route)

// A route of ExtraRoutes.kt as a place. A memory has the Memory page.
fun codexPlace(route: String) =
    if (isMemoryRoute(route)) Place("more/memory", route.substringAfter('#', "")) else Place(route)

// Where a link goes, null for nowhere. `chat` is the open one.
fun placeFor(link: DeepLink, chat: Place): Place? = when {
    link.codexRoute != null -> codexPlace(link.codexRoute)
    link.row != null -> if (taskOf(link) != null) Place(Tab.Tasks.route) else Place(link.row)
    link.action == Shortcut.ADD_TASK -> Place(TALK_ROUTE)
    link.action == Shortcut.NEW_CHAT -> Place(NEW_ROUTE)
    link.chat != null || link.session != null -> chatPage(link, chat)
    link.page == PULL_PAGE -> pullPlace(link)
    link.page == "sketches" -> Place("more/sketches", link.sketch.orEmpty())
    link.page == "settings" -> Place("more/settings", settingsGroup(link.slug).orEmpty())
    link.page != null -> Place("more/${link.page}")
    else -> viewPlace(link.view, chat)
}

// The chat, or Going live or a pull request of its project.
private fun chatPage(link: DeepLink, chat: Place) = when (link.page) {
    DEPLOY_PAGE -> Place(DEPLOY_ROUTE)
    PULL_PAGE -> pullPlace(link)
    else -> chat
}

private fun pullPlace(link: DeepLink) = Place(PULLS_ROUTE, link.pr?.toString().orEmpty())

// The task a link opens over Tasks.
fun taskOf(link: DeepLink) = link.row?.takeIf { it.startsWith("task:") }?.substringAfter(':')

private val MORDIN_VIEWS =
    mapOf("talk" to TALK_ROUTE, "brief" to NEED_ROUTE + BRIEF, "go" to NEED_ROUTE + BRIEF)

private fun viewPlace(view: String?, chat: Place): Place? = when (view) {
    "assistant" -> HOME
    in MORDIN_VIEWS -> Place(MORDIN_VIEWS.getValue(view.orEmpty()))
    "agents" -> chat
    "chats", "sessions" -> Place(Tab.Sessions.route)
    "tasks" -> Place(Tab.Tasks.route)
    "meetings" -> Place(Tab.Meetings.route)
    // What was a page of its own is in the folders and the menu now.
    "folders", "tools" -> Place(Tab.Folders.route)
    "routines" -> Place(listRoute("jobs"))
    "explorer" -> Place("more/files")
    "wiki", "jobs", "board", "projects" -> Place(listRoute(view))
    "changes", "github", "terminal" -> Place("more/$view")
    else -> null
}
