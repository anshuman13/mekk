package no.pradhan.agentview.nativeapp.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Tabs
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette

// What the pages under a FloatingHeader have in common.

// The dots of a page with their menu.
@Composable
internal fun RoundMore(menu: @Composable ColumnScope.(close: () -> Unit) -> Unit) = RoundMenu("dots", "More", menu)

// A round button that opens a menu.
@Composable
internal fun RoundMenu(
    icon: String,
    label: String,
    menu: @Composable ColumnScope.(close: () -> Unit) -> Unit
) = Box {
    var open by remember { mutableStateOf(false) }
    RoundAction(icon, label, { open = true })
    Menu(open, { open = false }, round = true) { menu { open = false } }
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

private fun groupPad(inset: Dp) = PaddingValues(start = inset, top = Tokens.sp6, end = inset, bottom = Tokens.sp4)

// The name of a group of rows, which start as far in.
@Composable
internal fun GroupName(label: String?, first: Boolean, inset: Dp = Tokens.headPad) = Column(Modifier.fillMaxWidth()) {
    GroupLine(first)
    if (label != null) GroupLabel(label, Modifier.padding(groupPad(inset)))
}

// The name of a group that opens and closes.
@Composable
internal fun FoldName(label: String, first: Boolean, open: Boolean, onFold: () -> Unit) =
    Column(Modifier.fillMaxWidth()) {
        GroupLine(first)
        Row(
            Modifier.fillMaxWidth()
                .clickable(role = Role.Button, onClickLabel = if (open) "Close" else "Open", onClick = onFold)
                .heightIn(min = Tokens.touch).padding(groupPad(Tokens.headPad)),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp2)
        ) {
            GroupLabel(label)
            TileworkIcon(if (open) "fold-open" else "fold-shut", null, Tokens.stateIcon, tint = palette.fgQuiet)
        }
    }

// The end of a list that goes under the box at the bottom.
@Composable
internal fun BoxScope.FootFade() = Box(
    Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(Tokens.sp12)
        .background(Brush.verticalGradient(listOf(palette.bg.copy(alpha = 0f), palette.bg)))
)

// Mordin, as the circle with his letter.
@Composable
fun MordinMark(modifier: Modifier = Modifier) = Box(
    modifier.size(Tokens.iconMd).background(palette.primary, CircleShape).clearAndSetSemantics { },
    contentAlignment = Alignment.Center
) { Text("M", style = Type.label.copy(fontWeight = FontWeight.SemiBold), color = palette.onPrimary) }

// The top of a page about something in a folder: a session, a pull request or the folder itself.
@Composable
internal fun FolderHeader(folder: String, onBack: (() -> Unit)?, actions: (@Composable RowScope.() -> Unit)? = null) =
    FloatingHeader(
        onBack = onBack,
        shown = { 1f },
        title = {
            TileworkIcon("folder", null, Tokens.icon, tint = palette.fgMuted)
            OneLine(folder, Modifier.weight(1f, fill = false), style = Type.headline, color = palette.fgStrong)
        },
        actions = actions
    )

// The tabs of a page on one line, which scrolls when they do not fit. The chosen one is then in sight.
@Composable
internal fun PageTabs(tabs: List<TabItem>, shown: String, onShow: (String) -> Unit) {
    val scroll = rememberScrollState()
    val at = tabs.indexOfFirst { it.id == shown }
    LaunchedEffect(at, scroll.maxValue) {
        if (scroll.maxValue in 1..<Int.MAX_VALUE && at > 0) scroll.scrollTo(scroll.maxValue * at / tabs.lastIndex)
    }
    Row(Modifier.padding(bottom = Tokens.sp2).horizontalScroll(scroll)) { Tabs(tabs, shown, onShow, pills = true) }
}

// The large name of what a page is about, under its header.
@Composable
fun LargeTitle(text: String, modifier: Modifier = Modifier, lines: Int = 2) = Text(
    text,
    modifier.fillMaxWidth().padding(horizontal = Tokens.headPad, vertical = Tokens.sp2).semantics { heading() },
    style = Type.pageTitle,
    color = palette.fgStrong,
    maxLines = lines,
    overflow = TextOverflow.Ellipsis
)
