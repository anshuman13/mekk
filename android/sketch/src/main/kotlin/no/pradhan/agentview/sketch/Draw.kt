package no.pradhan.agentview.sketch

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row as Beside
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import io.github.anshuman13.tilework.ActionBar
import io.github.anshuman13.tilework.AppScaffold
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Checkbox
import io.github.anshuman13.tilework.Chevron
import io.github.anshuman13.tilework.Choice
import io.github.anshuman13.tilework.CodeBlock
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.ErrorState
import io.github.anshuman13.tilework.FloatingBar
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.NavBar
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.PageTitle
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Progress
import io.github.anshuman13.tilework.RailItem
import io.github.anshuman13.tilework.RowLabel
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.SegmentedControl
import io.github.anshuman13.tilework.SkeletonRows
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Switch
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Table
import io.github.anshuman13.tilework.TableColumn
import io.github.anshuman13.tilework.Tabs
import io.github.anshuman13.tilework.Tag
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Toggle
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

// A sketch drawn with the real parts of Tilework; put it in a `TileworkTheme`.
@Composable
fun SketchScreen(screen: Screen, state: Int = 0) = AppScaffold(
    bottomBar = {
        val pages = screen.side.map { RailItem(it.name, it.on, {}) { TileworkIcon(it.icon) } }
        val actions = screen.parts(state).firstNotNullOfOrNull { it["actions"] }
        when {
            actions != null -> actions.read<Actions>().let { ActionBar(it.count, {}) { it.end.forEach { Part(it) } } }
            pages.isEmpty() -> Unit
            screen.floating -> FloatingBar(pages.take(FLOATING), more = pages.drop(FLOATING))
            else -> NavBar(pages)
        }
    }
) { inset ->
    Column(Modifier.padding(inset).verticalScroll(rememberScrollState())) {
        screen.bar(state)?.let { bar ->
            PageHeader(bar.title, onBack = if (bar.back || bar.way.isNotEmpty()) ({}) else null) { bar.end.forEach { Part(it) } }
        }
        Placed(screen.parts(state).filter { "actions" !in it })
    }
}

// The rest of the pages open from the last button of the bar.
private const val FLOATING = 3

// What reaches the edges of the screen by itself; the rest gets the margin of the page.
private val WIDE = setOf(
    "title", "section", "list", "row", "tabs", "search", "empty", "failed", "loading",
    "board", "group", "pills", "filters", "facts"
)

@Composable
private fun Placed(parts: List<JsonObject>) = Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
    parts.forEach { part ->
        val margin = if (part.keys.single() in WIDE) Modifier else Modifier.padding(horizontal = Tokens.listPad)
        Column(margin) { Part(part) }
    }
}

private fun variant(look: String) = when (look) {
    "plain" -> ButtonVariant.Outlined
    "primary" -> ButtonVariant.Filled
    "danger" -> ButtonVariant.Danger
    "quiet" -> ButtonVariant.Plain
    else -> error("There is no button look \"$look\".")
}

internal fun status(tone: String) = Status.entries.find { it.name.equals(tone, ignoreCase = true) }
    ?: error("There is no tone \"$tone\".")

@Composable
internal fun Part(part: JsonObject) {
    val (word, with) = part.entries.single()
    when (word) {
        "section" -> with.read<Section>().let { s ->
            SectionHeader(s.title, action = if (s.end.isEmpty()) null else ({ s.end.forEach { Part(it) } }))
            Placed(s.body)
        }
        "list" -> with.read<Rows>().let { list ->
            list.rows.forEach { Row(it) }
            list.more?.let { Button(it, {}, variant = ButtonVariant.Plain, opens = true) }
        }
        "row" -> ButtonRow { with.jsonArray.forEach { Part(it.jsonObject) } }
        "card" -> Boxed { with.jsonArray.forEach { Inside(it.jsonObject) } }
        "new" -> with.read<Fresh>().let { new ->
            Boxed {
                Tag("New part: ${new.name}", Status.Info)
                Text(new.what)
            }
        }
        "title" -> with.read<Head>().let { head ->
            PageTitle(head.title)
            head.under?.let { HintLine(it) }
            if (head.end.isNotEmpty()) ButtonRow { head.end.forEach { Part(it) } }
        }
        "board" -> Lanes(with.read<Board>())
        "group" -> Rows(with.read<Group>())
        "props" -> Props(with.read<List<Fact>>())
        "facts" -> Facts(with.read<List<Fact>>())
        "pills" -> with.read<Pills>().let { p ->
            Tabs(p.of.map { TabItem(it.name, it.name, it.count) }, p.of[p.on].name, {}, pills = true)
        }
        "filters" -> Filters(with.read<List<On>>())
        "picker" -> Values(with.read<Values>())
        else -> Small(word, with)
    }
}

// `ButtonRow` brings the margin of the page, which a card already has.
@Composable
private fun Inside(part: JsonObject) = part["row"]?.let { row ->
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
        itemVerticalAlignment = Alignment.CenterVertically
    ) { row.jsonArray.forEach { Part(it.jsonObject) } }
} ?: Part(part)

@Composable
private fun Boxed(content: @Composable () -> Unit) = Panel {
    Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp4)) { content() }
}

@Composable
private fun Small(word: String, with: JsonElement) {
    when (word) {
        "button" -> with.read<Press>().let {
            Button(it.label, {}, variant = variant(it.look), icon = it.icon, enabled = !it.off)
        }
        "icon-button" -> with.read<Press>().let { IconBtn(checkNotNull(it.icon), it.label, {}) }
        "switch" -> Switch(with.jsonPrimitive.boolean, {}, "")
        "segments" -> with.read<Pick>().let { p -> SegmentedControl(p.of.map { Choice(it, it) }, p.of[p.on], {}) }
        "tabs" -> with.read<Pick>().let { p -> Tabs(p.of.map { TabItem(it, it) }, p.of[p.on], {}) }
        "banner" -> with.read<Note>().let { Banner(it.title, status = status(it.tone), action = it.button) }
        "empty" -> with.read<Nothing>().let {
            EmptyState(it.title, hint = it.text, icon = it.icon, action = it.button?.let { label ->
                { Button(label, {}, variant = ButtonVariant.Filled) }
            })
        }
        "failed" -> ErrorState(with.jsonPrimitive.content, onRetry = {})
        "text" -> Text(with.jsonPrimitive.content)
        "tag" -> with.read<Mark>().let { Tag(it.text, status(it.tone)) }
        "table" -> with.read<Grid>().let { grid ->
            Table(grid.columns.map { TableColumn(it) }, grid.rows)
        }
        "field" -> with.read<Input>().let {
            TextField(it.value, {}, label = it.label, hint = it.help)
        }
        "code" -> with.read<Code>().let { CodeBlock(it.text, lang = it.lang, colored = changed(it)) }
        "search" -> SearchField("", {}, with.jsonPrimitive.content)
        "progress" -> with.read<Work>().let {
            Text(it.label)
            Progress(it.done)
        }
        "loading" -> SkeletonRows(with.jsonPrimitive.int)
        else -> error("There is no part \"$word\" for the phone.")
    }
}

// The lines of a diff: added ones green, removed ones red.
@Composable
private fun changed(code: Code) = if (code.lang != "diff") {
    null
} else {
    val (added, removed) = palette.ok to palette.err
    buildAnnotatedString {
        code.text.lines().forEachIndexed { i, line ->
            if (i > 0) append('\n')
            when (line.firstOrNull()) {
                '+' -> withStyle(SpanStyle(color = added)) { append(line) }
                '-' -> withStyle(SpanStyle(color = removed)) { append(line) }
                else -> append(line)
            }
        }
    }
}

@Composable
internal fun Row(line: Line) {
    // The whole row is the switch, as in the settings.
    val on = line.control?.get("switch")?.jsonPrimitive?.boolean
    ListRow(
        title = line.title,
        meta = line.under,
        leading = when {
            line.tick != null -> ({ Checkbox(line.tick, {}, "", Modifier.width(Tokens.leadWidth)) })
            line.icon != null -> ({ TileworkIcon(line.icon, tint = status(line.tone).color()) })
            else -> null
        },
        state = if (line.end == null && line.lines == null) null else ({ End(line) }),
        below = if (line.props.isEmpty()) null else ({ line.props.forEach { Known(it) } }),
        muted = line.read,
        trailing = when {
            on != null -> null
            line.control != null -> ({ Part(line.control) })
            line.opens -> ({ Chevron() })
            else -> null
        },
        toggle = on?.let { Toggle(it) {} },
        onClick = if (on == null) ({}) else null
    )
}

@Composable
private fun End(line: Line) = Beside(horizontalArrangement = Arrangement.spacedBy(Tokens.sp2)) {
    line.end?.let { RowLabel(it, color = status(line.endTone).color()) }
    line.lines?.let { (added, removed) ->
        if (added > 0) RowLabel("+$added", color = palette.ok)
        if (removed > 0) RowLabel("\u2212$removed", color = palette.err)
    }
}
