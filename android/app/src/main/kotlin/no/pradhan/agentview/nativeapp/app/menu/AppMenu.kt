package no.pradhan.agentview.nativeapp.app.menu

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.SideDrawer
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberSideDrawer
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.track
import no.pradhan.agentview.nativeapp.settings.usedMac

// What the button at the top left of a page does.
fun Hub.openMenu() {
    track("sheet:more")
    shell.menu.value = true
}

// The menu over the whole app. onMacs asks for another Mac and leaves it open, and `go` opens the route of a page.
@Composable
fun AppMenu(hub: Hub, onMacs: () -> Unit, go: (String) -> Unit, content: @Composable () -> Unit) {
    val drawer = rememberSideDrawer()
    val scope = rememberCoroutineScope()
    val focus = LocalFocusManager.current
    val close = { scope.launch { drawer.close() } }
    LaunchedEffect(Unit) {
        hub.shell.menu.filter { it }.collect {
            hub.shell.menu.value = false
            focus.clearFocus()
            scope.launch { drawer.open() }
        }
    }
    // A link opens its page under the menu, so the menu goes.
    LaunchedEffect(Unit) { hub.link.filterNotNull().collect { close() } }
    SideDrawer(drawer, {
        MenuList(hub, onMacs) { page ->
            close()
            go(page)
        }
    }, content = content)
    // Added a frame after the menu shows, so it comes before the handlers of the page under it, also when Android
    // rebuilds both at once, as on a theme change.
    var backCloses by remember { mutableStateOf(false) }
    LaunchedEffect(drawer.isOpen) {
        withFrameNanos { }
        backCloses = drawer.isOpen
    }
    if (backCloses) BackHandler { close() }
}

@Composable
private fun MenuList(hub: Hub, onMacs: () -> Unit, go: (String) -> Unit) {
    val deploy by hub.deploy.collectAsStateWithLifecycle()
    val hidden by hub.hiddenFeatures.collectAsStateWithLifecycle()
    val restart by hub.restart.collectAsStateWithLifecycle()
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical = Tokens.sp4)) {
        MacHead(hub, onMacs)
        shownGroups(deploy, hidden).forEach { g ->
            Text(
                g.label,
                Modifier.padding(start = Tokens.sp4 + Tokens.listPad, top = Tokens.sp8, bottom = Tokens.sp2)
                    .semantics { heading() },
                style = Type.callout.copy(fontWeight = FontWeight.SemiBold),
                color = palette.fgQuiet
            )
            g.pages.forEach { p ->
                val waits = RESTART_WAITS.takeIf { p.route == SETTINGS_ROUTE && restart != null }
                MenuRow(p.label, p.icon, waits) { go(p.route) }
            }
        }
    }
}

// The Mac in use, which a tap changes.
@Composable
private fun MacHead(hub: Hub, onClick: () -> Unit) = ListRow(
    "Mekk",
    usedMac(hub),
    leading = {
        Box(
            Modifier.size(Tokens.controlMd).background(palette.primary, RoundedCornerShape(Tokens.radius)),
            contentAlignment = Alignment.Center
        ) { TileworkIcon("vm", null, Tokens.iconMd, tint = palette.onPrimary) }
    },
    trailing = { TileworkIcon("up-down", "Switch Mac", Tokens.stateIcon, tint = palette.fgQuiet) },
    modifier = Modifier.padding(horizontal = Tokens.sp4).clip(RoundedCornerShape(Tokens.radius)),
    onClick = onClick
)

@Composable
private fun MenuRow(label: String, icon: String, line: String?, onClick: () -> Unit) = ListRow(
    label,
    line,
    leading = { TileworkIcon(icon) },
    // The icon box is as wide as the glyph, so icons, title and group names all start 24dp in.
    leadMin = Tokens.icon,
    compact = true,
    modifier = Modifier.padding(horizontal = Tokens.sp4).clip(RoundedCornerShape(Tokens.radius))
        .heightIn(min = Tokens.touch),
    onClick = onClick
)
