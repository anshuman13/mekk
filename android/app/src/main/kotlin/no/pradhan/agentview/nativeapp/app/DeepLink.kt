package no.pradhan.agentview.nativeapp.app

import no.pradhan.agentview.nativeapp.finance.financeTab
import java.net.URI
import java.net.URLDecoder

data class DeepLink(
    val view: String? = null,
    val page: String? = null,
    val chat: String? = null,
    val session: String? = null,
    val action: String? = null,
    val slug: String? = null,
    val codexRoute: String? = null,
    val term: String? = null,
    val symbol: String? = null,
    val financeView: String? = null,
    // A sketch's path, from a chat only: no link from outside sets it.
    val sketch: String? = null,
    // It started the app, so there is no screen to go back to.
    val starts: Boolean = false,
    // To the transcript of a build, not its tasks. From inside the app only.
    val transcript: Boolean = false,
    // The Mac a chat is on.
    val mac: String? = null,
    // A row as a route: "task:<key>", "meeting:<key>", "job:<key>", a task of the Board as "card:<key>", or a project
    // as "project:<name>".
    val row: String? = null,
    // The pull request that "page=pull" opens.
    val pr: Int? = null
)

private val ROW_PARAMS =
    mapOf("task" to "task", "meeting" to "meeting", "routine" to "job", "card" to "card", "project" to "project")

fun listOfRow(row: String) = DeepLink(
    view = when (row.substringBefore(':')) {
        "task" -> "tasks"
        "meeting" -> "meetings"
        "card" -> "board"
        "project" -> "projects"
        else -> "routines"
    }
)

fun sketchLink(path: String) = DeepLink(page = "sketches", sketch = path)

val PAGE_IDS = listOf("sketches", "travel", "finance", "usage", "deploy", "mcp", "settings", "memory")

const val DEPLOY_PAGE = "deploy"
const val PULL_PAGE = "pull"

fun parseDeepLink(uri: String?): DeepLink? {
    val query = uri?.let { runCatching { URI(it).rawQuery }.getOrNull() } ?: return null
    val params = query.split('&').filter { it.isNotEmpty() }.associate {
        val k = it.substringBefore('=')
        k to URLDecoder.decode(it.substringAfter('=', ""), "UTF-8")
    }
    fun get(k: String) = params[k]?.takeIf { it.isNotEmpty() }
    val page = get("page")?.takeIf { it in PAGE_IDS || it == PULL_PAGE }
    val finance = page == "finance"
    val financeView = financeTab(get("view")).takeIf { finance }
    val link = DeepLink(
        get("view").takeIf {
            !finance
        },
        page,
        get("chat"),
        get("session"),
        get("action")?.takeIf {
            it == Shortcut.NEW_CHAT || it == Shortcut.ADD_TASK
        },
        get("slug"),
        symbol = get("symbol")?.takeIf { finance }?.uppercase(),
        financeView = financeView,
        mac = get("mac"),
        row = ROW_PARAMS.firstNotNullOfOrNull { (k, route) -> get(k)?.let { "$route:$it" } },
        pr = get("pr")?.takeIf { page == PULL_PAGE }?.toIntOrNull(),
    )
    return link.takeIf { it != DeepLink() }
}
