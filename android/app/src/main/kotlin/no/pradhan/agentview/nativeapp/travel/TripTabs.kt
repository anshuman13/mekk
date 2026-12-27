package no.pradhan.agentview.nativeapp.travel

import android.graphics.BitmapFactory
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.AnnotatedString
import androidx.lifecycle.viewModelScope
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import io.github.anshuman13.tilework.rememberCopyText
import io.github.anshuman13.tilework.stateLine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.ChangedElsewhere
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.TickRow
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

private val NOW = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm", Locale.ROOT)
private val TIME_W = Tokens.sp24

// The plan of a trip by day. While it is under way the next item stands on top with its booking code, and the days that
// are over are behind a line at the end.
@Composable
internal fun Plan(hub: Hub, t: OpenTrip, onAdd: () -> Unit, onOpen: (PlanItem) -> Unit) {
    val (trip, day) = t.trip to today()
    val now = if (tripState(trip, day) == "now") LocalDateTime.now().format(NOW) else null
    val next = now?.let { nextItem(trip.plan, it) }
    if (next != null) NextItem(next, day) { onOpen(next) }
    if (t.also.isNotEmpty()) {
        GroupName("Also now", next == null, Tokens.listPad)
        t.also.forEach { TripRow(it) { t.onOther(it.id) } }
    }
    if (trip.plan.isEmpty()) {
        NoPlan(hub, t, onAdd)
        return
    }
    val (ahead, over) = if (now == null) groupPlan(trip.plan) to emptyList() else daysAhead(trip.plan, now)
    val days = ahead.map { PlanDay(it.day, it.items - setOfNotNull(next)) }.filter { it.items.isNotEmpty() }
    days.forEachIndexed { i, d -> PlanDayRows(d, day, i == 0 && next == null && t.also.isEmpty(), onOpen) }
    if (days.isEmpty() && next == null) HintLine("Nothing more planned")
    if (over.isNotEmpty()) EarlierDays(over, day, onOpen)
}

@Composable
private fun EarlierDays(over: List<PlanDay>, today: String, onOpen: (PlanItem) -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    if (open) {
        over.forEach { PlanDayRows(it, today, false, onOpen, over = true) }
    } else {
        MoreRow("Show ${plural(over.size, "earlier day")}", { open = true }, start = Tokens.listPad)
    }
}

@Composable
private fun NoPlan(hub: Hub, t: OpenTrip, onAdd: () -> Unit) {
    val buttons = @Composable {
        Column(
            verticalArrangement = Arrangement.spacedBy(Tokens.sp6),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Button("Add to the plan", onAdd, variant = ButtonVariant.Filled)
            if (!hub.readOnly) Button("Ask an agent", { hub.askAbout(t) })
        }
    }
    EmptyState("Nothing planned yet", icon = "calendar", small = false, action = buttons)
}

@Composable
private fun PlanDayRows(
    d: PlanDay,
    today: String,
    first: Boolean,
    onOpen: (PlanItem) -> Unit,
    over: Boolean = false
) {
    GroupName(dayLabel(d.day, today), first, Tokens.listPad)
    d.items.forEach { i ->
        ListRow(
            i.title,
            itemMeta(i).ifEmpty { null },
            leading = { ItemLead(i) },
            leadMin = TIME_W,
            dense = true,
            muted = over,
            onClick = { onOpen(i) }
        )
    }
}

@Composable
private fun ItemLead(i: PlanItem) = Row(verticalAlignment = Alignment.CenterVertically) {
    Text(i.start, Modifier.width(TIME_W), style = Type.subheadline, color = palette.fgMuted, maxLines = 1)
    TileworkIcon(KIND_ICONS[i.kind].orEmpty(), null, Tokens.icon, tint = palette.fgMuted)
}

// What comes next, or runs now. A tap on its code copies it.
@Composable
private fun NextItem(i: PlanItem, today: String, onOpen: () -> Unit) {
    val copy = rememberCopyText()
    val day = if (i.day == today) "" else "${dayLabel(i.day, today)} "
    Panel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
        Row(
            Modifier.fillMaxWidth().clickable(onClick = onOpen),
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp6),
            verticalAlignment = Alignment.CenterVertically
        ) {
            TileworkIcon(KIND_ICONS[i.kind].orEmpty(), null, Tokens.icon, tint = palette.fgMuted)
            Column(Modifier.weight(1f)) {
                Text("Next, ${day}at ${i.start}", style = Type.subheadline, color = palette.fgMuted)
                Text(i.title, style = Type.title, color = palette.fgStrong)
                if (i.place.isNotEmpty()) Text(i.place, style = Type.subheadline, color = palette.fgMuted)
            }
        }
        if (i.ref.isNotEmpty()) {
            Row(
                Modifier.fillMaxWidth().clickable(onClickLabel = "Copy") { copy(i.ref, "Booking code") }
                    .heightIn(min = Tokens.touch),
                horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Booking code", Modifier.weight(1f), style = Type.body, color = palette.fg)
                Text(i.ref, style = Mono, color = palette.fg)
                TileworkIcon("copy", null, Tokens.icon, tint = palette.fgMuted)
            }
        }
    }
}

@Composable
internal fun Checklist(hub: Hub, t: OpenTrip) {
    val trip = t.trip
    var flipped by remember(trip.checklist) { mutableStateOf(emptyMap<String, Boolean>()) }
    val scope = rememberCoroutineScope()
    if (trip.checklist.isEmpty()) {
        EmptyState(
            "No checklist",
            icon = "checklist",
            small = false,
            action = if (hub.readOnly) {
                null
            } else {
                { Button("Ask an agent", { hub.askAbout(t) }) }
            }
        )
    }
    trip.checklist.forEach { c ->
        val done = flipped[c.id] ?: c.done
        val toggle = {
            flipped = flipped + (c.id to !done)
            scope.launch {
                val ok = hub.travelWrite("Could not save the checklist") { travel.check(trip.id, c.id, !done) }
                if (!ok) flipped = flipped + (c.id to done)
            }
            Unit
        }
        TickRow(c.text, done, toggle)
    }
}

// The receipts without an amount first, then the ones the total counts.
@Composable
internal fun ReceiptList(sorted: List<Receipt>, uploading: Int, onPhoto: () -> Unit, onOpen: (String) -> Unit) {
    if (uploading > 0) HintLine("Adding ${plural(uploading, "receipt")}")
    if (sorted.isEmpty()) {
        if (uploading == 0) {
            EmptyState("No receipts yet", icon = "file-media", small = false, action = {
                Button("Take a photo", onPhoto, variant = ButtonVariant.Filled)
            })
        }
        return
    }
    val (fill, counted) = sorted.partition(::toFillIn)
    if (fill.isNotEmpty()) GroupName("To fill in", true, Tokens.listPad)
    fill.forEach { r ->
        val said = receiptAmount(r)
        ReceiptRow(r, if (r.read == "pending") AnnotatedString(said) else stateLine(said, palette.err), null, onOpen)
    }
    if (counted.isEmpty()) return
    GroupName("Counted", fill.isEmpty(), Tokens.listPad)
    counted.forEach { ReceiptRow(it, receiptMeta(it), receiptAmount(it), onOpen) }
    HintLine("Together ${totalsText(counted).replace(" + ", " and ")}")
}

@Composable
private fun ReceiptRow(r: Receipt, line: CharSequence, amount: String?, onOpen: (String) -> Unit) = ListRow(
    receiptName(r, today()),
    line.ifEmpty { null },
    leading = {
        TileworkIcon(if (isImage(r)) "file-media" else "file", null, Tokens.icon, tint = palette.fgMuted)
    },
    dense = true,
    fitState = true,
    state = amount?.let { { Text(it, style = Type.body, color = palette.fg) } },
    onClick = { onOpen(r.id) }
)

// Outlives the page, since leaving it saves too.
private fun Hub.saveNote(trip: String, note: TripNote, saved: () -> Unit) {
    if (!note.waits) return
    viewModelScope.launch {
        var mine = true
        val sent = travelWrite("Could not save the notes") {
            mine = note.save { text, was -> travel.saveNotes(trip, text, was) }
        }
        if (!sent) return@launch
        notify(if (mine) "Notes saved" else "The note was changed on the Mac too. Notes shows both.")
        saved()
    }
}

// The notes as plain text on the page. They save when you leave them, and with Save.
@Composable
internal fun Notes(hub: Hub, trip: Trip, reload: () -> Unit) {
    val again by rememberUpdatedState(reload)
    val save = { note: TripNote -> hub.saveNote(trip.id, note) { again() } }
    val note = rememberSaveable(
        trip.id,
        saver = listSaver<TripNote, String>(
            { listOf(it.typed, it.base) },
            { (typed, base) -> TripNote(hub.unsaved, trip.id, trip.notes, typed to base, save) }
        )
    ) { TripNote(hub.unsaved, trip.id, trip.notes, onChoice = save) }
    LaunchedEffect(trip.notes) { note.follow(trip.notes) }
    DisposableEffect(note) { onDispose { if (!hub.readOnly) save(note) } }
    Column {
        InlineField(
            note.typed,
            note::type,
            "Notes",
            Modifier.fillMaxWidth().heightIn(min = Tokens.spark).padding(horizontal = Tokens.headPad),
            placeholder = "Notes"
        )
        ChangedElsewhere(note, Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4))
        if (note.waits) {
            Text(
                "Not saved yet. It is kept on this phone.",
                Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp4),
                style = Type.subheadline,
                color = palette.warn
            )
            Row(Modifier.padding(horizontal = Tokens.headPad)) {
                Button("Save", { save(note) }, variant = ButtonVariant.Filled)
            }
        }
    }
}

internal suspend fun receiptImage(hub: Hub, id: String, maxPx: Int): ImageBitmap? = withContext(Dispatchers.IO) {
    attempt {
        val bytes = hub.travel.file(id)
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        var sample = 1
        while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= maxPx) sample *= 2
        BitmapFactory.decodeByteArray(
            bytes,
            0,
            bytes.size,
            BitmapFactory.Options().apply {
                inSampleSize = sample
            }
        )?.asImageBitmap()
    }.getOrNull()
}
