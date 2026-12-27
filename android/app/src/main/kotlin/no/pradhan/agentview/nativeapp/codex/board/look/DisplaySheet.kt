package no.pradhan.agentview.nativeapp.codex.board.look

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.RoundCard
import io.github.anshuman13.tilework.RoundChip
import io.github.anshuman13.tilework.RoundRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette

private const val MOST_LINES = 3

// How many lines a title may have.
private val LINES = (1..MOST_LINES).toList()

private fun linesText(lines: Int) = if (lines == 1) "1 line" else "$lines lines"

// An option with its value, whose others open in a menu.
@Composable
private fun <T> Option(
    label: String,
    options: List<T>,
    now: T,
    name: (T) -> String,
    line: Boolean = true,
    pick: (T) -> Unit
) = Box {
    var open by remember { mutableStateOf(false) }
    RoundRow(label, value = name(now), line = line, onClick = { open = true })
    Box(Modifier.align(Alignment.BottomEnd).padding(end = Tokens.sp8)) {
        Menu(open, { open = false }, round = true) {
            options.forEach { o ->
                MenuItem(name(o), "", {
                    open = false
                    pick(o)
                }, checked = o == now)
            }
        }
    }
}

@Composable
internal fun SheetHeading(text: String, modifier: Modifier = Modifier) = Text(
    text,
    modifier.semantics { heading() },
    style = Type.callout.copy(fontWeight = FontWeight.SemiBold),
    color = palette.fgQuiet
)

@Composable
private fun RowProperties(onReset: () -> Unit, chips: @Composable () -> Unit) = Column {
    Row(
        Modifier.fillMaxWidth().padding(start = Tokens.headPad, top = Tokens.sp4, end = Tokens.sp4),
        verticalAlignment = Alignment.CenterVertically
    ) {
        SheetHeading("Row properties", Modifier.weight(1f))
        Text(
            "Reset",
            Modifier.clickable(role = Role.Button, onClick = onReset).padding(Tokens.sp6),
            style = Type.callout,
            color = palette.fgQuiet
        )
    }
    Row(
        Modifier.padding(start = Tokens.listPad, top = Tokens.sp2, end = Tokens.listPad, bottom = Tokens.sp16),
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
    ) { chips() }
}

// How the Board shows its tasks.
@Composable
internal fun DisplaySheet(look: Look, onLook: (Look) -> Unit, onDismiss: () -> Unit) =
    Sheet(onDismiss, null, padded = false, round = true) {
        RoundCard {
            Option("Grouping", Grouping.entries, look.grouping, { it.label }, line = false) {
                onLook(look.copy(grouping = it))
            }
            Option("Ordering", Ordering.entries, look.ordering, { it.label }) {
                onLook(look.copy(ordering = it, reversed = false))
            }
            val (first, last) = look.ordering.first to look.ordering.last
            if (first.isNotEmpty()) {
                Option("Sort", listOf(false, true), look.reversed, { if (it) last else first }) {
                    onLook(look.copy(reversed = it))
                }
            }
        }
        RoundCard {
            Option("Completed tasks", Completed.entries, look.completed, { it.label }, line = false) {
                onLook(look.copy(completed = it))
            }
            RoundRow("Show sub-tasks", on = look.subtasks, onToggle = { onLook(look.copy(subtasks = it)) })
        }
        RoundCard {
            Option("Maximum title length", LINES, look.lines, ::linesText, line = false) {
                onLook(look.copy(lines = it))
            }
        }
        RowProperties({ onLook(look.reset()) }) {
            RoundChip("Status", look.showStatus, { onLook(look.copy(showStatus = it)) })
            RoundChip("Project", look.showProject, { onLook(look.copy(showProject = it)) })
        }
    }

private val YES_NO = listOf(true, false)

private fun nameOrder(reversed: Boolean) = if (reversed) "Z–A" else "A–Z"

@Composable
private fun ListingOrder(listing: Listing, onListing: (Listing) -> Unit) = RoundCard {
    Option("Grouping", YES_NO, listing.grouped, { if (it) "Status" else "No grouping" }, line = false) {
        onListing(listing.copy(grouped = it))
    }
    Option("Ordering", YES_NO, listing.byName, { if (it) "Name" else "Manual" }) {
        onListing(listing.copy(byName = it, reversed = false))
    }
    if (listing.byName) {
        Option("Sort", listOf(false, true), listing.reversed, ::nameOrder) {
            onListing(listing.copy(reversed = it))
        }
    }
}

// How the Projects page lists them.
@Composable
internal fun ListingSheet(listing: Listing, onListing: (Listing) -> Unit, onDismiss: () -> Unit) =
    Sheet(onDismiss, null, padded = false, round = true) {
        ListingOrder(listing, onListing)
        RoundCard {
            Option("Closed projects", YES_NO, listing.completed, { if (it) "All" else "None" }, line = false) {
                onListing(listing.copy(completed = it))
            }
        }
        RoundCard {
            Option("Maximum title length", LINES, listing.lines, ::linesText, line = false) {
                onListing(listing.copy(lines = it))
            }
            RoundRow("Show description", on = listing.about, onToggle = { onListing(listing.copy(about = it)) })
        }
        RowProperties({ onListing(Listing()) }) {
            RoundChip("Status", listing.status, { onListing(listing.copy(status = it)) })
        }
    }
