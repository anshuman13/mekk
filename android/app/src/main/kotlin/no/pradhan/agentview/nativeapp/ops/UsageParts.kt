package no.pradhan.agentview.nativeapp.ops

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.BiasAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.chartColor
import io.github.anshuman13.tilework.palette

// What Usage and an account's sheet draw: a limit with its bar, the frame of a chart, and a bar for each day.

private const val FULL = 100f
private const val WEEK_DAYS = 7
private const val MIDDLE = 0.5f
private val PLOT_H = Tokens.sp24 + Tokens.sp24 + Tokens.sp24

@Composable
internal fun LimitLine(r: LimitRow, modifier: Modifier = Modifier) = Column(
    modifier.fillMaxWidth().padding(horizontal = Tokens.headPad, vertical = Tokens.sp4)
        .semantics(mergeDescendants = true) { },
    Arrangement.spacedBy(Tokens.sp4)
) {
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        Text(r.label, Modifier.weight(1f), style = Type.body, color = palette.fg)
        Text("${r.left}% left", style = Type.body, color = palette.fgMuted)
    }
    Box(Modifier.fillMaxWidth().height(Tokens.sp2).clip(CircleShape).background(palette.hover)) {
        val fill = if (r.hot) palette.err else palette.primary
        Box(Modifier.fillMaxWidth((r.pct / FULL).coerceIn(0f, 1f)).fillMaxHeight().background(fill, CircleShape))
    }
    if (r.text.isNotEmpty()) {
        Text(r.text, style = Type.meta, color = if (r.hot) palette.err else palette.fgMuted)
    }
}

@Composable
internal fun ChartBox(title: String, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) =
    Column(
        modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp6).fillMaxWidth()
            .border(Tokens.hairline, palette.borderCard, RoundedCornerShape(Tokens.radiusLg)).padding(Tokens.sp6),
        Arrangement.spacedBy(Tokens.sp6)
    ) {
        Text(
            title,
            Modifier.semantics { heading() },
            style = Type.body.copy(fontWeight = FontWeight.SemiBold),
            color = palette.fgStrong
        )
        content()
    }

// The tokens of each day. A tap on a day shows its number.
@Composable
internal fun TokenDays(days: List<UsageDay>, title: String) {
    var at by remember(days) { mutableStateOf<UsageDay?>(null) }
    val top = remember(days) { scaleTop(days.maxOfOrNull(::dayTotal) ?: 0) }
    val (most, half) = scaleTexts(top)
    ChartBox(title, Modifier.semantics { contentDescription = barsSummary(days) }) {
        val says = at?.let { "${axisDay(it.day)}: ${tokenWords(dayTotal(it))}" }.orEmpty()
        Text(says, style = Type.meta, color = palette.fgMuted)
        Box(Modifier.fillMaxWidth().height(PLOT_H).padding(vertical = Tokens.sp4)) {
            ScaleLine(most, 0f)
            ScaleLine(half, MIDDLE)
            ScaleLine("0", 1f)
            Row(Modifier.fillMaxSize().padding(end = Tokens.sp16)) {
                days.forEach { d ->
                    val part = (dayTotal(d) / top).toFloat()
                    Box(
                        Modifier.weight(1f).fillMaxHeight().clickable { at = d }.padding(horizontal = Tokens.sp1),
                        Alignment.BottomCenter
                    ) {
                        val ink = if (d == at) palette.fgStrong else chartColor(0)
                        Box(Modifier.fillMaxWidth().fillMaxHeight(part).background(ink))
                    }
                }
            }
        }
        DayNames(days)
    }
}

@Composable
private fun BoxScope.ScaleLine(text: String, at: Float) = Row(
    Modifier.align(BiasAlignment(-1f, 2 * at - 1)).fillMaxWidth().height(Tokens.hairline),
    verticalAlignment = Alignment.CenterVertically
) {
    Box(Modifier.weight(1f).fillMaxHeight().background(palette.border))
    Text(
        text,
        Modifier.width(Tokens.sp16).wrapContentHeight(unbounded = true),
        style = Type.caption,
        color = palette.fgMuted,
        textAlign = TextAlign.End
    )
}

// Every day of a week, and of a month one a week.
@Composable
private fun DayNames(days: List<UsageDay>) = Row(Modifier.fillMaxWidth().padding(end = Tokens.sp16)) {
    val week = days.size <= WEEK_DAYS
    days.filterIndexed { i, _ -> week || i % WEEK_DAYS == 0 }.forEach {
        Text(
            if (week) axisDay(it.day).substringBefore(' ') else axisDay(it.day),
            Modifier.weight(1f),
            style = Type.caption,
            color = palette.fgMuted,
            textAlign = if (week) TextAlign.Center else TextAlign.Start,
            maxLines = 1
        )
    }
}
