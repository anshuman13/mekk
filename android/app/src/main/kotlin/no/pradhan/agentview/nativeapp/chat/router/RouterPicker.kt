package no.pradhan.agentview.nativeapp.chat.router

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Toggle
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.settings.GroupHint
import no.pradhan.agentview.nativeapp.settings.RowGroup
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageLine

private const val ROWS = 10

// How many more rows a tap adds: a search can match hundreds and the list is not lazy, because it is also in a sheet.
private const val MORE_ROWS = 20

// What picking a model is for: the note on the one in use, and the button of the others.
internal class UseWords(val now: String, val button: String)

private val FOR_SESSION = UseWords("This session uses it", "Use it for this session")

// The model of one session. current is its id, or null for the one new sessions use; onUse gets the route to send.
@Composable
fun RouterPicker(hub: Hub, current: String?, onUse: (String) -> Unit, modifier: Modifier = Modifier) {
    val router = rememberRouter(hub, fresh = false)
    val view = router.view
    Column(modifier) {
        router.failed?.let { if (view != null) HintLine(it, error = true) }
        if (view == null) {
            NoModels(router)
        } else {
            RouterModels(
                router,
                view,
                current ?: view.selection?.id,
                FOR_SESSION,
                enabled = !hub.readOnly,
                onUse = { onUse(routeOf(it)) }
            )
        }
    }
}

@Composable
internal fun NoModels(router: RouterState) {
    val why = router.failed
    if (why == null) Loading("Reading the models") else NotLoaded(why, small = true, onRetry = { router.read(true) })
}

// A search over the starred models and the rest, each with its price. A press opens the model's sheet, the only place
// that uses one. The server takes no model from a list it could not refresh, so then there is none.
@Composable
internal fun RouterModels(
    router: RouterState,
    view: RouterView,
    current: String?,
    words: UseWords,
    enabled: Boolean,
    onUse: (RouterModel) -> Unit
) = Column {
    var query by remember { mutableStateOf("") }
    var opened by remember { mutableStateOf<RouterModel?>(null) }
    if (view.catalog.stale) return@Column NoAnswer(router)
    val models = view.catalog.models
    val starred = view.favorites.toSet()
    SearchField(query, { query = it }, "Find a model")
    val use = { m: RouterModel -> words.now.takeIf { m.id == current } }
    if (query.isBlank()) {
        val rest = remember(models, starred, current) { others(models, starred, current) }
        ModelGroup("Starred", starred.map { modelOf(models, it) }, use) { opened = it }
        ModelGroup("All", rest, use, first = starred.isEmpty()) { opened = it }
    } else {
        val found = searched(models, query)
        if (found.isEmpty()) EmptyState("No model named \"${query.trim()}\"")
        ModelGroup("Found", found, use, key = query) { opened = it }
    }
    opened?.let { m ->
        val onStar = { on: Boolean -> router.star(m.id, on) }.takeIf { enabled }
        val press = { onUse(m) }.takeIf { enabled && m.id != current }
        ModelSheet(m, m.id in starred, onStar, words.button, press) { opened = null }
    }
}

@Composable
private fun NoAnswer(router: RouterState) = RowGroup(null, {
    ListRow(
        "OpenRouter does not answer",
        "A model can be picked when it is back",
        trailing = { Button("Retry", { router.read(true) }, enabled = !router.busy) }
    )
})

@Composable
private fun ModelGroup(
    title: String,
    models: List<RouterModel>,
    use: (RouterModel) -> String?,
    key: String = title,
    first: Boolean = true,
    onOpen: (RouterModel) -> Unit
) = Column {
    var limit by remember(key) { mutableIntStateOf(ROWS) }
    if (models.isEmpty()) return@Column
    GroupName(title, first, inset = Tokens.listPad)
    models.take(limit).forEach { m ->
        ListRow(
            modelName(m.id),
            modelLine(m, use(m)),
            trailing = { Text(shortPrice(m), style = Type.body, color = palette.fgMuted) },
            onClick = { onOpen(m) }
        )
    }
    val more = minOf(models.size - limit, MORE_ROWS)
    if (more > 0) MoreRow("Show $more more", { limit += MORE_ROWS }, start = Tokens.listPad)
}

@Composable
private fun ModelSheet(
    model: RouterModel,
    starred: Boolean,
    onStar: ((Boolean) -> Unit)?,
    button: String,
    onUse: (() -> Unit)?,
    onDismiss: () -> Unit
) = Sheet(onDismiss, modelName(model.id), padded = false, full = false) {
    PageLine(makerName(model.id))
    val star = @Composable {
        ListRow("Star", toggle = Toggle(starred, enabled = onStar != null) { onStar?.invoke(it) })
    }
    RowGroup(
        null,
        { SettingsRow("A million tokens in, out", value = shortPrice(model).replace(" / ", ", ")) },
        { SettingsRow("Longest session", value = model.context?.let { "${contextText(it)} tokens" } ?: "Not known") },
        star
    )
    val costs = costsText(model).takeIf { model.billing != "free" }
    val tools = if (model.tools) "It can use tools." else "It cannot use tools."
    GroupHint(listOfNotNull(costs, tools, model.id).joinToString(" "))
    if (onUse != null) {
        Button(
            button,
            {
                onDismiss()
                onUse()
            },
            Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
            variant = ButtonVariant.Filled,
            size = ButtonSize.Lg,
            fill = true
        )
    }
}
