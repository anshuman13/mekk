package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.HeaderFade
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette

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

// A list under its large title, or under the tabs of its part. The tabs stay at the top while the rows go under them.
@Composable
internal fun TitledList(
    list: LazyListState,
    title: (@Composable () -> Unit)? = null,
    tabs: (@Composable () -> Unit)? = null,
    rows: LazyListScope.() -> Unit
) {
    val shown = fadeShown(list::scrolled)
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            if (title != null) {
                item(key = "title") {
                    title()
                    if (tabs == null) Spacer(Modifier.height(Tokens.sp6))
                }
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
