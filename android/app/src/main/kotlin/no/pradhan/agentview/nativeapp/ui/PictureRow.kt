package no.pradhan.agentview.nativeapp.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.snapping.SnapPosition
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PageSize
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.keepScrollInside
import io.github.anshuman13.tilework.palette

private const val ROW_WIDTH = 0.7f
private const val LARGE_WIDTH = 0.84f
private const val ROW_RATIO = 0.81f

// One picture of a row. draw fills the space it gets; large says that it stands in the large view, where it may be
// zoomed. state is a short word before the count, such as "Built".
class RowPicture(
    val key: String,
    val name: String,
    val state: String = "",
    val draw: @Composable (large: Boolean) -> Unit
)

// Every page takes a part of the width, so the edge of the next picture shows.
private class PartOf(private val part: Float) : PageSize {
    override fun Density.calculateMainAxisPageSize(availableSpace: Int, pageSpacing: Int) =
        (availableSpace * part).toInt()
}

// Pictures beside each other, one at a time, swiped sideways. A tap opens them large at the same picture. side is the
// padding of the page around the row, so the pictures run to its edges. large draws the view after a tap; without it
// that is LargePictures with nothing under it.
@Composable
fun PictureRow(
    pictures: List<RowPicture>,
    modifier: Modifier = Modifier,
    title: String = "Pictures",
    side: Dp = 0.dp,
    large: (@Composable (start: Int, onDismiss: () -> Unit) -> Unit)? = null
) {
    var open by rememberSaveable { mutableStateOf<Int?>(null) }
    val shape = RoundedCornerShape(Tokens.radiusSheet)
    Swiped(pictures, rememberPagerState { pictures.size }, ROW_WIDTH, side, modifier.toEdges(side)) { i, picture ->
        Column(
            Modifier.fillMaxWidth().clip(shape).background(palette.groupCard)
                .clickable(onClickLabel = "Open ${picture.name} large") { open = i }
        ) {
            // The name under it says what it is, so a screen reader skips the picture.
            Box(Modifier.fillMaxWidth().aspectRatio(ROW_RATIO).clearAndSetSemantics {}, Alignment.Center) {
                picture.draw(false)
            }
            Caption(picture, i, pictures.size)
        }
    }
    open?.takeIf { it in pictures.indices }?.let { start ->
        if (large != null) large(start) { open = null } else LargePictures(title, pictures, start, { open = null })
    }
}

// The pictures of a row in a sheet, as large as it has room for. foot stands under them, about the one that shows.
@Composable
fun LargePictures(
    title: String,
    pictures: List<RowPicture>,
    start: Int,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    foot: (@Composable ColumnScope.(RowPicture) -> Unit)? = null
) {
    val pager = rememberPagerState(start) { pictures.size }
    Sheet(onDismiss, title, padded = false) {
        Column(modifier.height(sheetHeight()).keepScrollInside().padding(bottom = Tokens.sp8)) {
            PicturePages(pictures, Modifier.weight(1f), pager)
            if (foot != null) pictures.getOrNull(pager.settledPage)?.let { foot(it) }
        }
    }
}

// The large pictures by themselves, for a page that is about them.
@Composable
fun PicturePages(
    pictures: List<RowPicture>,
    modifier: Modifier = Modifier,
    pager: PagerState = rememberPagerState { pictures.size }
) = Swiped(pictures, pager, LARGE_WIDTH, Tokens.listPad, modifier) { i, picture ->
    Column(Modifier.fillMaxWidth()) {
        val shape = RoundedCornerShape(Tokens.radiusSheet)
        Box(Modifier.weight(1f).fillMaxWidth().clip(shape), Alignment.Center) { picture.draw(true) }
        Caption(picture, i, pictures.size)
    }
}

// As wide as the page it stands in, over the padding at both of its sides.
private fun Modifier.toEdges(side: Dp) = if (side == 0.dp) {
    this
} else {
    layout { measurable, room ->
        val out = side.roundToPx()
        val wide = measurable.measure(room.copy(minWidth = 0, maxWidth = room.maxWidth + 2 * out))
        layout(room.maxWidth, wide.height) { wide.place(-out, 0) }
    }
}

@Composable
private fun Swiped(
    pictures: List<RowPicture>,
    pager: PagerState,
    part: Float,
    side: Dp,
    modifier: Modifier = Modifier,
    page: @Composable (Int, RowPicture) -> Unit
) = HorizontalPager(
    pager,
    modifier.fillMaxWidth(),
    contentPadding = PaddingValues(horizontal = side),
    pageSize = PartOf(if (pictures.size > 1) part else 1f),
    pageSpacing = Tokens.sp5,
    verticalAlignment = Alignment.Top,
    snapPosition = SnapPosition.Start,
    key = { pictures[it].key }
) { i -> page(i, pictures[i]) }

@Composable
private fun Caption(picture: RowPicture, at: Int, count: Int) = Row(
    Modifier.fillMaxWidth().heightIn(min = Tokens.touch).padding(horizontal = Tokens.sp7),
    Arrangement.spacedBy(Tokens.sp4),
    Alignment.CenterVertically
) {
    OneLine(picture.name, Modifier.weight(1f), style = Type.subheadline, color = palette.fg)
    if (picture.state.isNotEmpty()) Text(picture.state, style = Type.subheadline, color = palette.fgMuted)
    if (count > 1) Text("${at + 1} of $count", style = Type.subheadline, color = palette.fgMuted)
}
