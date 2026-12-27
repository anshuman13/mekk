package no.pradhan.agentview.nativeapp.settings

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuLabel
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.app.Feature
import no.pradhan.agentview.nativeapp.app.UsedFeature
import no.pradhan.agentview.nativeapp.app.featureRows
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.featureUseCounts
import no.pradhan.agentview.nativeapp.app.hub.setHiddenFeatures
import no.pradhan.agentview.nativeapp.app.lastUsed
import no.pradhan.agentview.nativeapp.app.splitText
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.shownRows
import java.time.LocalDate

private const val SHOWN = 5
private const val WEEK = 7
private const val MONTH = 30

// Settings, Feature use: every feature the Mac has counted for the last 7 or 30 days, those never used with a button
// that hides them, and the hidden ones.
@Composable
internal fun FeatureUse(hub: Hub) {
    val (load, reload) = rememberLoad { hub.featureUseCounts() }
    val counts = load.data
    var span by remember { mutableIntStateOf(MONTH) }
    val on by hub.featureUse.collectAsStateWithLifecycle()
    val hidden by hub.hiddenFeatures.collectAsStateWithLifecycle()
    val today = LocalDate.now().toString()
    if (on) {
        PageTabs(listOf(WEEK, MONTH).map { TabItem("$it", "$it days") }, "$span") { span = it.toInt() }
    }
    if (counts == null) {
        if (load.error.isNotEmpty()) {
            NotLoaded("Could not load feature use", small = false, raw = load.error, onRetry = reload)
        }
        return
    }
    val rows = remember(counts, span) { featureRows(counts.days, today, span, counts.clients) }
    val used = rows.used.reversed()
    if (on) {
        Features("Used", used.filter { it.feature.id !in hidden }, first = true) { UsedRow(hub, it, span, today) }
        Features("Not used", rows.never.filter { it.id !in hidden }, first = false) { HideRow(hub, it, hides = true) }
    }
    Features("Hidden", (used.map { it.feature } + rows.never).filter { it.id in hidden }, first = !on) {
        HideRow(hub, it, hides = false)
    }
}

@Composable
private fun <T> Features(label: String, rows: List<T>, first: Boolean, row: @Composable (T) -> Unit) {
    var all by remember { mutableStateOf(false) }
    if (rows.isEmpty()) return
    val shown = shownRows(rows.size, all, SHOWN)
    GroupName(label, first, inset = Tokens.listPad)
    rows.take(shown).forEach { row(it) }
    if (shown < rows.size) MoreRow("Show ${rows.size - shown} more", { all = true }, start = Tokens.listPad)
}

// How often it was used; a long press says when and on what, and hides it.
@Composable
private fun UsedRow(hub: Hub, u: UsedFeature, span: Int, today: String) {
    val n = if (span == WEEK) u.n7 else u.n30
    val split = splitText(if (span == WEEK) u.split7 else u.split30)
    val menu: @Composable ColumnScope.(() -> Unit) -> Unit = { close ->
        MenuLabel("${plural(n, "time")} · ${lastUsed(u.last, today)}")
        if (split.isNotEmpty()) MenuLabel(split)
        if (u.feature.hideable) {
            MenuSeparator()
            MenuItem("Hide", "eye-closed", {
                close()
                hub.hide(u.feature, true)
            }, enabled = !hub.readOnly)
        }
    }
    ListRow(
        u.feature.label,
        trailing = { Text("$n", style = Type.body, color = palette.fgMuted) },
        menu = menu,
        menuButton = false
    )
}

@Composable
private fun HideRow(hub: Hub, f: Feature, hides: Boolean) = ListRow(
    f.label,
    trailing = if (f.hideable) {
        { Button(if (hides) "Hide" else "Show", { hub.hide(f, hides) }, enabled = !hub.readOnly) }
    } else {
        null
    }
)

private fun Hub.hide(f: Feature, on: Boolean) {
    val hidden = hiddenFeatures.value
    val next = if (on) hidden + f.id else hidden - f.id
    setHiddenFeatures(next, "${f.label} ${if (on) "hidden" else "shown"}", hidden, ::notify)
}
