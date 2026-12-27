package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.HeaderFade
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.goBack
import no.pradhan.agentview.nativeapp.app.menu.listRoute
import no.pradhan.agentview.nativeapp.app.menu.openMenu

// What the pages of the Board have in common: round buttons over a page whose large title and tabs scroll under them.

// The widths of the grey lines while the Board loads, as parts of the page.
private const val BONE_LONG = 0.75f
private const val BONE_SHORT = 0.55f
private const val BONES = 8

// How far a page has scrolled, in pixels. Past the title the exact distance does not matter.
internal fun LazyListState.scrolled() =
    if (firstVisibleItemIndex > 0) Int.MAX_VALUE else firstVisibleItemScrollOffset

// The small title comes as the large one goes, and the fade a little before it.
@Composable
internal fun titleShown(scrolled: () -> Int): () -> Float {
    val (from, to) = with(LocalDensity.current) { Tokens.sp10.toPx() to Tokens.touch.toPx() }
    return { (scrolled() - from) / (to - from) }
}

@Composable
internal fun fadeShown(scrolled: () -> Int): () -> Float {
    val to = with(LocalDensity.current) { Tokens.sp20.toPx() }
    return { scrolled() / to }
}

// The dots of a page with their menu.
@Composable
internal fun RoundMore(menu: @Composable ColumnScope.(close: () -> Unit) -> Unit) = Box {
    var open by remember { mutableStateOf(false) }
    RoundAction("dots", "More", { open = true })
    Menu(open, { open = false }, round = true) { menu { open = false } }
}

@Composable
internal fun ItemHeader(
    onBack: () -> Unit,
    scrolled: () -> Int = { 0 },
    title: (@Composable RowScope.() -> Unit)? = null,
    actions: (@Composable RowScope.() -> Unit)? = null
) = FloatingHeader(onBack = onBack, shown = titleShown(scrolled), title = title, actions = actions)

@Composable
internal fun RowScope.SmallTitle(text: String) =
    OneLine(text, Modifier.weight(1f, fill = false), style = Type.headline, color = palette.fgStrong)

// The two pages of the Board.
internal enum class BoardSide(val label: String, val route: String) {
    Tasks("Tasks", "board"),
    Projects("Projects", "projects")
}

@Composable
private fun SideSwitch(side: BoardSide, large: Boolean, style: TextStyle, onOpen: () -> Unit) = Row(
    Modifier.clip(CircleShape).clickable(role = Role.Button, onClickLabel = "Switch page", onClick = onOpen),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.gapXs)
) {
    val ink = if (large) palette.fgFaint else palette.fgQuiet
    Text(side.label, style = style.copy(fontWeight = FontWeight.Medium), color = ink)
    TileworkIcon("up-down", null, if (large) Tokens.stateIcon else Tokens.arc, tint = palette.fgQuiet)
}

// The name of the Board with the page that shows, which opens the other one.
@Composable
private fun SideName(hub: Hub, side: BoardSide, large: Boolean) = Box {
    var open by remember { mutableStateOf(false) }
    val style = if (large) Type.pageTitle else Type.headline
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
    ) {
        TileworkIcon("stack", null, Tokens.icon, tint = palette.hueGreen)
        val heading = if (large) Modifier.semantics { heading() } else Modifier
        Text("Board", heading, style = style, color = palette.fgStrong)
        SideSwitch(side, large, style) { open = true }
    }
    Menu(open, { open = false }, round = true) {
        BoardSide.entries.forEach { to ->
            MenuItem(to.label, "", {
                open = false
                if (to != side) hub.move { it.closeTo(Place(listRoute(to.route))) }
            }, checked = to == side)
        }
    }
}

@Composable
internal fun SideHeader(hub: Hub, side: BoardSide, list: LazyListState, actions: @Composable RowScope.() -> Unit) {
    val history by hub.history.collectAsStateWithLifecycle()
    FloatingHeader(
        onBack = { hub.goBack(false) }.takeIf { history.canGoBack },
        onMenu = hub::openMenu,
        shown = titleShown(list::scrolled),
        title = { SideName(hub, side, large = false) },
        actions = actions
    )
}

@Composable
internal fun SideTitle(hub: Hub, side: BoardSide) =
    Box(Modifier.padding(horizontal = Tokens.headPad)) { SideName(hub, side, large = true) }

// A list under its large title. The tabs stay at the top while the rows go under them.
@Composable
internal fun TitledList(
    list: LazyListState,
    title: @Composable () -> Unit,
    tabs: (@Composable () -> Unit)? = null,
    rows: LazyListScope.() -> Unit
) {
    val shown = fadeShown(list::scrolled)
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            item(key = "title") {
                title()
                if (tabs == null) Spacer(Modifier.height(Tokens.sp6))
            }
            if (tabs != null) {
                stickyHeader(key = "tabs") {
                    Box(Modifier.padding(top = Tokens.sp2)) {
                        HeaderFade(shown, Modifier.matchParentSize())
                        tabs()
                    }
                }
            }
            rows()
        }
        if (tabs == null) HeaderFade(shown)
    }
}

// The line that parts a group of rows from the group above.
@Composable
private fun GroupLine(first: Boolean) {
    if (!first) Box(Modifier.fillMaxWidth().height(Tokens.hairline).background(palette.border))
}

@Composable
private fun GroupLabel(label: String, modifier: Modifier = Modifier) = Text(
    label,
    modifier.semantics { heading() },
    style = Type.callout.copy(fontWeight = FontWeight.SemiBold),
    color = palette.fgQuiet,
    maxLines = 1,
    overflow = TextOverflow.Ellipsis
)

private val GROUP_PAD =
    PaddingValues(start = Tokens.headPad, top = Tokens.sp6, end = Tokens.headPad, bottom = Tokens.sp4)

// The name of a group of rows.
@Composable
internal fun GroupName(label: String?, first: Boolean) = Column(Modifier.fillMaxWidth()) {
    GroupLine(first)
    if (label != null) GroupLabel(label, Modifier.padding(GROUP_PAD))
}

// The name of a group that opens and closes.
@Composable
internal fun FoldName(label: String, first: Boolean, open: Boolean, onFold: () -> Unit) =
    Column(Modifier.fillMaxWidth()) {
        GroupLine(first)
        Row(
            Modifier.fillMaxWidth()
                .clickable(role = Role.Button, onClickLabel = if (open) "Close" else "Open", onClick = onFold)
                .heightIn(min = Tokens.touch).padding(GROUP_PAD),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp2)
        ) {
            GroupLabel(label)
            TileworkIcon(if (open) "fold-open" else "fold-shut", null, Tokens.stateIcon, tint = palette.fgQuiet)
        }
    }

@Composable
private fun Bone(part: Float, color: Color) =
    Box(Modifier.fillMaxWidth(part).height(Tokens.sp6).background(color, CircleShape))

@Composable
internal fun LoadingRows(what: String) = Column(
    Modifier.fillMaxSize().clearAndSetSemantics { contentDescription = what }
) {
    repeat(BONES) { i ->
        Row(
            Modifier.fillMaxWidth().height(Tokens.touch).padding(horizontal = Tokens.headPad),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
        ) {
            Box(Modifier.size(Tokens.icon).background(palette.sunken, CircleShape))
            Bone(if (i % 2 == 0) BONE_LONG else BONE_SHORT, palette.sunken)
        }
    }
}
