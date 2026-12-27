package no.pradhan.agentview.nativeapp.app.menu

import no.pradhan.agentview.nativeapp.app.shownFeature

// A page of the menu. `route` is its place in the app's navigation, except Status, which is a sheet.
class MenuPage(val route: String, val label: String, val icon: String)

class MenuGroup(val label: String, val pages: List<MenuPage>)

const val FINANCE_ROUTE = "more/finance"
const val MEMORY_PAGE = "more/memory"
const val SETTINGS_ROUTE = "more/settings"
const val FILES_ROUTE = "more/files"
const val CHANGES_ROUTE = "more/changes"
const val PULLS_ROUTE = "more/github"
const val DEPLOY_ROUTE = "more/deploy"
const val MCP_ROUTE = "more/mcp"
const val STATUS = "status"

const val RESTART_WAITS = "Server restart waiting"

private const val LISTS = "list/"

fun listRoute(key: String) = LISTS + key

fun isListRoute(route: String) = route.startsWith(LISTS)

// What is not under the tabs of the two parts. The rest of a project's tools are on the page of its folder.
val MENU = listOf(
    MenuGroup(
        "Mordin",
        listOf(
            MenuPage(listRoute("slack"), "Slack", "comment"),
            MenuPage(listRoute("wiki"), "Library", "book"),
            MenuPage(listRoute("jobs"), "Routines", "clock"),
            MenuPage(MEMORY_PAGE, "Memory", "lightbulb"),
            MenuPage(FINANCE_ROUTE, "Finance", "graph-line"),
            MenuPage("more/travel", "Travel", "briefcase"),
        )
    ),
    MenuGroup(
        "Code",
        listOf(
            MenuPage("more/terminal", "Terminal", "terminal"),
            MenuPage("more/sketches", "Sketches", "sketch"),
            MenuPage(DEPLOY_ROUTE, "Going live", "rocket"),
        )
    ),
    MenuGroup(
        "This Mac",
        listOf(
            MenuPage(STATUS, "Status", "pulse"),
            MenuPage("more/usage", "Usage", "dashboard"),
            MenuPage(SETTINGS_ROUTE, "Settings", "settings-gear"),
        )
    ),
)

// The names of the pages the menu does not have, for a chat that asks what is open.
private val OTHERS = mapOf(FILES_ROUTE to "Files", CHANGES_ROUTE to "Source control", MCP_ROUTE to "MCP servers")

fun menuLabel(route: String): String? =
    MENU.flatMap { it.pages }.firstOrNull { it.route == route }?.label ?: OTHERS[route]

private val PROJECT_ROUTES = setOf(FILES_ROUTE, "more/terminal", CHANGES_ROUTE, PULLS_ROUTE)

// The id a page is counted and hidden by (FeatureUseLogic.kt).
fun featureOf(route: String) = when {
    route in PROJECT_ROUTES -> route.replaceFirst('/', ':')
    isListRoute(route) -> route.replaceFirst('/', ':')
    else -> "page:${route.substringAfter('/')}"
}

// Without the hidden pages, and without Going live where the Mac has none. A group with nothing left goes too.
fun shownGroups(deploy: Boolean, hidden: Collection<String>) = MENU.map { g ->
    MenuGroup(
        g.label,
        g.pages.filter { (it.route != DEPLOY_ROUTE || deploy) && shownFeature(featureOf(it.route), hidden) }
    )
}.filter { it.pages.isNotEmpty() }
