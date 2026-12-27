package no.pradhan.agentview.nativeapp.app

import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.isListRoute
import no.pradhan.agentview.nativeapp.codex.meetings.after.partOf
import no.pradhan.agentview.nativeapp.net.protocolJson

// Saved state has little room, and nobody goes back further.
private const val MAX_PLACES = 40

// A screen of the app: a tab, a chat, a page of the menu, or a route of ExtraRoutes.kt such as "meeting:<key>".
@Serializable
data class Place(
    val route: String,
    // What it shows: the chat, agent, spec, sketch, memory or settings page.
    val id: String = "",
    // The chat a spec belongs to.
    val chat: String = "",
    // A build's transcript, which is a step of its own over its tasks or its page.
    val transcript: Boolean = false,
    // Reached by a step aside, so the next one takes its place.
    val aside: Boolean = false,
    // Rises when the tab goes to its top, which starts it afresh.
    val fresh: Int = 0
) {
    // With an id it is something opened over the tab, such as a pull request.
    val tab get() = Tab.entries.firstOrNull { it.route == route && id.isEmpty() }

    // What the screen keeps is saved under this. The two views of a build share it.
    val key get() = "$route/$id~$fresh"

    // The # part only says where in the page to go, but the pages behind a meeting are steps of their own.
    private val page get() = route.substringBefore('#') to partOf(route)

    fun same(p: Place) = id == p.id && transcript == p.transcript && page == p.page
}

val HOME = Place(Tab.Codex.route)

// The one history of the app, the shown screen last. Each place is in it once: opening it again moves it to the end.
@Serializable
data class History(val places: List<Place> = listOf(HOME)) {
    val top get() = places.last()

    // What shows behind a new session that is written.
    val under get() = places.getOrNull(places.size - 2) ?: HOME

    val canGoBack get() = places.size > 1 || top.route != HOME.route

    // The tab that is marked: a chat belongs to Sessions, a page of the menu to none.
    val tab: Tab?
        get() = places.asReversed().firstNotNullOfOrNull { p ->
            when {
                p.tab != null -> listOf(p.tab)
                overChat(p.route) -> listOf(Tab.Sessions)
                isMenuPage(p.route) -> listOf(null)
                else -> null
            }
        }?.first()

    fun go(to: Place): History {
        val fresh = places.firstOrNull { it.same(to) }?.fresh ?: to.fresh
        return History((places.filterNot { it.same(to) } + to.copy(fresh = fresh)).takeLast(MAX_PLACES))
    }

    // The part that is marked. A page of the Mac, such as Settings, belongs to the one it was opened from.
    val part: Part get() = places.asReversed().firstNotNullOfOrNull(Place::part) ?: Part.Mordin

    // Closes the shown place for the one it stands over, also when it was opened without that one.
    fun closeTo(under: Place): History {
        val rest = History(places.dropLast(1))
        return if (rest.places.lastOrNull()?.same(under) == true) rest else rest.go(under)
    }

    // Back to a page that is under this one. When it is not there, it comes in the place of those that `passed` names.
    fun backTo(to: Place, passed: (Place) -> Boolean): History {
        val i = places.indexOfFirst { it.same(to) }
        return if (i >= 0) History(places.take(i + 1)) else History(places.dropLastWhile(passed)).go(to)
    }

    // To a chat or agent beside this one. Back goes to where you were before the first such step.
    fun aside(to: Place): History {
        val from = if (top.aside) History(places.dropLast(1).ifEmpty { listOf(HOME) }) else this
        return if (from.top.same(to)) from else from.go(to.copy(aside = true))
    }

    // A tap on a tab. The one you are on closes what is over it and goes to its top.
    fun tap(to: Tab): History {
        val at = places.indexOfLast { it.tab != null }
        if (tab != to || places.getOrNull(at)?.tab != to) return go(Place(to.route))
        return History(places.take(at) + places[at].let { it.copy(fresh = it.fresh + 1) })
    }

    // A tap on a part goes to the tab you left it on. In that part already, it goes to the top of it.
    fun tap(to: Part): History {
        val last = places.lastOrNull { it.tab?.part == to }?.tab ?: to.tabs.first()
        return if (part == to) tap(last) else go(Place(last.route))
    }

    // Opened from outside while the app was not running: the page that holds it goes under it.
    fun start(to: Place): History = (holder(to)?.let { go(Place(it.route)) } ?: this).go(to)

    // Places that are passed over are forgotten too, and Mordin is always the last.
    fun back(passed: (Place) -> Boolean = { false }) =
        History(places.dropLast(1).dropLastWhile(passed).ifEmpty { listOf(HOME) })

    // A page that has become another one is no step to go back to.
    fun without(route: String) = History(places.filterNot { it.route == route }.ifEmpty { listOf(HOME) })

    fun encode() = protocolJson.encodeToString(this)
}

fun historyOf(saved: String?): History =
    saved?.let { runCatching { protocolJson.decodeFromString<History>(it) }.getOrNull() }
        ?.takeIf { it.places.isNotEmpty() } ?: History()

private val CODE_PAGES = setOf("files", "changes", "terminal", "sketches", "deploy", "github").map { "more/$it" }

private val MAC_PAGES = setOf("more/usage", "more/settings", "more/mcp", ORIGIN_ROUTE, AWAY_ROUTE)

private val Place.part: Part?
    get() = when {
        tab != null -> tab?.part
        overChat(route) || route == FOLDER_ROUTE || route in CODE_PAGES -> Part.Code
        route in MAC_PAGES -> null
        else -> Part.Mordin
    }

private fun isMenuPage(route: String) = route.startsWith("more/") || isListRoute(route) || route == ORIGIN_ROUTE

private fun holder(p: Place): Tab? = when {
    overChat(p.route) -> Tab.Sessions
    p.route.startsWith("meeting:") || p.route.startsWith("series:") -> Tab.Meetings
    p.route.startsWith(CARD_ROUTE) -> Tab.Board
    p.route.startsWith(PROJECT_ROUTE) -> Tab.Projects
    p.route == PULLS_ROUTE && p.id.isNotEmpty() -> Tab.Pulls
    else -> null
}
