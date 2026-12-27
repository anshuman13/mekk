package no.pradhan.agentview.sketch

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Chip
import io.github.anshuman13.tilework.ChipRow
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.PropPanel
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Tabs
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.color

// The parts of a page about work, as desktop/sketch/src/work.rs has them. A phone has no room for lanes beside each other,
// so it shows one at a time.

@Composable
internal fun Lanes(board: Board) = Column {
    val on = board.lanes[board.on]
    Tabs(board.lanes.map { TabItem(it.title, it.title, it.count) }, on.title, {}, pills = true)
    on.cards.forEach { card ->
        Row(Line(card.title, card.meta, icon = on.icon, tone = on.tone, props = card.props))
    }
}

@Composable
internal fun Rows(group: Group) = Column {
    // The mark of a header is grey on the phone; the rows have the colour.
    SectionHeader(group.title, count = group.count?.toString(), icon = group.icon)
    group.rows.forEach { Row(it) }
    group.more?.let { Button(it, {}, variant = ButtonVariant.Plain, opens = true) }
}

@Composable
internal fun Known(fact: Fact, onClick: (() -> Unit)? = null) =
    PropChip(fact.text, icon = fact.icon, tint = status(fact.tone).color(), done = fact.done, onClick = onClick)

@Composable
internal fun Props(facts: List<Fact>) =
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) { facts.forEach { Known(it) } }

@Composable
internal fun Facts(facts: List<Fact>) =
    PropPanel(Modifier.padding(horizontal = Tokens.listPad)) { facts.forEach { Known(it) {} } }

@Composable
internal fun Filters(on: List<On>) = ChipRow {
    on.forEach { Chip("${it.name}: ${it.value}", {}, on = true, trailingIcon = "close", trailingLabel = "Remove") }
    IconBtn("add", "Add a filter", {})
}

@Composable
internal fun Values(picker: Values) = Panel {
    SectionHeader(picker.title)
    picker.search?.let { SearchField("", {}, it) }
    picker.values.forEach { v ->
        val lead = v.icon?.let<String, @Composable () -> Unit> { { TileworkIcon(it, tint = status(v.tone).color()) } }
        ChoiceRow(v.name, null, v.on, {}, leading = lead)
    }
}
