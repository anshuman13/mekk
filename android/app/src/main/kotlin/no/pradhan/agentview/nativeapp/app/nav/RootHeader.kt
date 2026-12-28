package no.pradhan.agentview.nativeapp.app.nav

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.DotState
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.LocalMenuDot
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.StatusDot
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.track
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.featureOf
import no.pradhan.agentview.nativeapp.app.menu.openMenu
import no.pradhan.agentview.nativeapp.app.shownFeature
import no.pradhan.agentview.nativeapp.codex.search.SEARCH_ROUTE
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.RoundMenu
import no.pradhan.agentview.nativeapp.ui.RoundMore

// The top of a tab: the menu, the name of the part and the search, over the tabs of the part. note is a muted word
// after the name, filter what its list shows, and menu what the dots of the page have.
@Composable
internal fun RootHeader(
    hub: Hub,
    tab: Tab,
    note: String? = null,
    filter: (@Composable ColumnScope.(close: () -> Unit) -> Unit)? = null,
    menu: (@Composable ColumnScope.(close: () -> Unit) -> Unit)? = null
) = Column {
    Box {
        FloatingHeader(
            onMenu = hub::openMenu,
            shown = { 1f },
            title = {
                Text(
                    tab.part.label,
                    Modifier.semantics { heading() },
                    style = Type.pageTitle,
                    color = palette.fgStrong,
                    maxLines = 1
                )
                if (note != null) Text(note, style = Type.meta, color = palette.fgMuted, maxLines = 1)
            },
            actions = {
                if (filter != null) RoundMenu("filter", "Filter", filter)
                RoundAction("search", "Search", { hub.go(Place(SEARCH_ROUTE)) })
                if (menu != null) RoundMore(menu)
            }
        )
        LocalMenuDot.current?.let {
            val beside = Tokens.headPad + Tokens.buttonMd - Tokens.dot - Tokens.gapXs
            StatusDot(DotState.Warn, Modifier.align(Alignment.TopStart).padding(start = beside, top = Tokens.sp4), it)
        }
    }
    PartTabs(hub, tab)
}

@Composable
private fun PartTabs(hub: Hub, tab: Tab) {
    val hidden by hub.hiddenFeatures.collectAsStateWithLifecycle()
    val tabs = remember(tab.part, hidden) {
        tab.part.tabs.filter { it.route != PULLS_ROUTE || shownFeature(featureOf(it.route), hidden) }
    }
    PageTabs(
        tabs.map { TabItem(it.name, it.label) },
        tab.name,
        { name ->
            val to = Tab.valueOf(name)
            hub.track("tab:${name.lowercase()}")
            hub.move { it.tap(to) }
        }
    )
}
