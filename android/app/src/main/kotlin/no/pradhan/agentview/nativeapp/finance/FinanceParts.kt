package no.pradhan.agentview.nativeapp.finance

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuLabel
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LocalAway
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageTabs
import java.text.NumberFormat
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs

private const val DOTS = "••••••"
private const val YEAR_CHARS = 4

// What Finance's tabs and pages share: how a number, a day and a price row look, and how a load that failed reads.
private val NB = Locale.forLanguageTag("nb-NO")
private val DAY = DateTimeFormatter.ofPattern("d MMM", Locale.ENGLISH)
private val DAY_AND_YEAR = DateTimeFormatter.ofPattern("d MMM yyyy", Locale.ENGLISH)
private val LONG_DAY = DateTimeFormatter.ofPattern("d MMMM", Locale.ENGLISH)
private val LONG_DAY_AND_YEAR = DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)
internal val DIGITS = TextStyle(fontFeatureSettings = "tnum")

// An amount in NOK. Every amount on Finance is in NOK unless it names another currency.
internal fun kroner(n: Double): String = NumberFormat.getIntegerInstance(NB).format(Math.round(n))

// The same amount with its currency.
internal fun nokText(n: Double): String = "${kroner(n)} kr"

// A change always carries its sign, because colour alone does not say which way it went.
internal fun signedKroner(n: Double): String {
    val whole = Math.round(n).toDouble()
    val sign = if (whole > 0) "+" else if (whole < 0) "−" else ""
    return sign + kroner(abs(whole))
}

// The colour of a gain or loss; none, or zero, is plain text.
@Composable
internal fun tone(n: Double?) = when { n == null || n == 0.0 -> palette.fg
    n > 0 -> palette.gain
    else -> palette.loss }

fun localDay(now: Long): String = Instant.ofEpochMilli(now).atZone(ZoneId.systemDefault()).toLocalDate().toString()

// "2 Dec", with the year when it is not this one.
internal fun dayText(day: String, today: String): String = runCatching {
    LocalDate.parse(day).format(if (day.take(YEAR_CHARS) == today.take(YEAR_CHARS)) DAY else DAY_AND_YEAR)
}.getOrDefault(day)

// "3 February", with the year when it is not this one.
internal fun longDay(day: String, today: String): String = runCatching {
    LocalDate.parse(day).format(if (day.take(YEAR_CHARS) == today.take(YEAR_CHARS)) LONG_DAY else LONG_DAY_AND_YEAR)
}.getOrDefault(day)

// Words with some of them stronger, for the line under a large number.
internal fun words(vararg parts: Pair<String, Boolean>, strong: Color): AnnotatedString = buildAnnotatedString {
    parts.filter { it.first.isNotEmpty() }.forEachIndexed { i, (text, isStrong) ->
        if (i > 0) append(' ')
        if (isStrong) withStyle(SpanStyle(strong, fontWeight = FontWeight.Medium)) { append(text) } else append(text)
    }
}

// The one large number of a page, how it moved and what it leaves out.
@Composable
internal fun BigNumber(value: String, line: CharSequence? = null, note: String? = null) = Column(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.headPad, vertical = Tokens.sp4)
        .semantics(mergeDescendants = true) {}
) {
    Text(value, style = Type.display.merge(DIGITS), color = palette.fgStrong)
    if (!line.isNullOrEmpty()) {
        Text(
            line as? AnnotatedString ?: AnnotatedString(line.toString()),
            style = Type.body.merge(DIGITS),
            color = palette.fgMuted
        )
    }
    if (note != null) Text(note, style = Type.subheadline, color = palette.fgMuted)
}

// The periods under a chart.
@Composable
internal fun Periods(all: List<String>, range: String, onRange: (String) -> Unit) =
    Box(Modifier.padding(top = Tokens.sp4)) { PageTabs(all.map { TabItem(it, it) }, range, onRange) }

@Composable
internal fun ChartRoom(content: @Composable () -> Unit) =
    Column(Modifier.padding(horizontal = Tokens.headPad).padding(top = Tokens.sp4)) { content() }

// Stands for a number that is hidden; TalkBack says so instead of reading the dots.
@Composable
internal fun Dots(style: TextStyle = Type.body) = Text(
    DOTS,
    Modifier.clearAndSetSemantics { contentDescription = "Hidden" },
    style = style,
    color = palette.fgMuted
)

// A tab while amounts are hidden: its names with dots, and the way to show them.
internal fun LazyListScope.hiddenTab(what: String, names: List<String>, onShow: () -> Unit) {
    item(key = "hidden") {
        Column(Modifier.fillMaxWidth().padding(horizontal = Tokens.headPad, vertical = Tokens.sp4)) {
            Dots(Type.display)
            Text(what, style = Type.body, color = palette.fgMuted)
        }
    }
    items(names, key = { "hidden:$it" }) { ListRow(it, state = { Dots() }, fitState = true) }
    item(key = "show") {
        Box(Modifier.fillMaxWidth().padding(top = Tokens.sp12), contentAlignment = Alignment.Center) {
            Button("Show amounts", onShow)
        }
    }
}

// How the small second line at the end of a row reads.
internal class Under(val text: String, val tone: Double? = null)

// The number at the end of a row, over how it moved.
@Composable
internal fun EndNumber(value: String, under: Under? = null) = Column(horizontalAlignment = Alignment.End) {
    Text(value, style = Type.body.merge(DIGITS), color = palette.fg, maxLines = 1)
    if (under != null) {
        val color = if (under.tone == null || under.tone == 0.0) palette.fgMuted else tone(under.tone)
        Text(under.text, style = Type.subheadline.merge(DIGITS), color = color, maxLines = 1)
    }
}

// A row of money or a price: its name over one muted line, and its number at the end.
@Composable
internal fun MoneyRow(
    name: String,
    line: CharSequence?,
    value: String,
    under: Under? = null,
    lead: (@Composable () -> Unit)? = null,
    menu: (@Composable ColumnScope.(dismiss: () -> Unit) -> Unit)? = null,
    // The dots of the menu show. Else a long press opens it.
    dots: Boolean = false,
    onClick: (() -> Unit)? = null
) = ListRow(
    name,
    line?.ifEmpty { null },
    leading = lead,
    leadMin = Tokens.sp4,
    dense = true,
    fitState = true,
    menu = menu,
    menuButton = dots,
    state = { EndNumber(value, under) },
    onClick = onClick
)

// A row of a card: what it says, one muted line, and its number or a chevron.
internal class Fact(
    val name: String,
    val value: String = "",
    val line: String? = null,
    val warn: Boolean = false,
    val tone: Double? = null,
    val onClick: (() -> Unit)? = null
)

// Facts of one thing on a card, with a name over it.
@Composable
internal fun Facts(facts: List<Fact>, name: String? = null) {
    if (facts.isEmpty()) return
    if (name != null) GroupName(name, true)
    val shape = RoundedCornerShape(Tokens.radiusRound)
    Column(
        Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4).fillMaxWidth().clip(shape)
            .background(palette.groupCard)
    ) {
        facts.forEachIndexed { i, f ->
            if (i > 0) Hairline(Modifier.padding(horizontal = Tokens.sp6))
            FactLine(f)
        }
    }
}

@Composable
private fun FactLine(f: Fact) {
    val tap = f.onClick?.let { Modifier.clickable(role = Role.Button, onClick = it) } ?: Modifier
    Row(
        Modifier.fillMaxWidth().then(tap).heightIn(min = Tokens.touch)
            .padding(horizontal = Tokens.sp6, vertical = Tokens.sp5),
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Text(f.name, style = Type.body, color = palette.fg)
            val ink = if (f.warn) palette.warn else palette.fgMuted
            if (!f.line.isNullOrEmpty()) Text(f.line, style = Type.subheadline, color = ink)
        }
        val color = f.tone?.let { tone(it) } ?: palette.fg
        if (f.value.isNotEmpty()) Text(f.value, style = Type.body.merge(DIGITS), color = color)
        if (f.onClick != null) TileworkIcon("chevron-right", null, Tokens.iconSm, tint = palette.fgMuted)
    }
}

internal fun factsMenu(vararg facts: String?): (@Composable ColumnScope.(() -> Unit) -> Unit)? {
    val shown = facts.filterNotNull().filter { it.isNotEmpty() }
    if (shown.isEmpty()) return null
    return { shown.forEach { MenuLabel(it) } }
}

// A page without its data: still loading, or what failed with one way on.
@Composable
internal fun Waiting(what: String, error: String, onRetry: () -> Unit) {
    if (error.isEmpty()) {
        Loading("Loading $what…")
    } else {
        NotLoaded("Could not load $what", small = false, raw = error, onRetry = onRetry)
    }
}

// Over data that is there from an earlier load, when the last one failed.
@Composable
internal fun NotUpdated(onRetry: () -> Unit) {
    if (!LocalAway.current) MoreRow("Not updated, try again", onRetry, start = Tokens.listPad)
}
