package no.pradhan.agentview.nativeapp.travel

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewModelScope
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.chat.composer.Attach
import no.pradhan.agentview.nativeapp.chat.composer.rememberAttach
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.RoundMenu
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhereHeader

internal enum class TripTab { Plan, Checklist, Receipts, Notes }

private val TABS = TripTab.entries.map { TabItem(it.name, it.name) }

// What stands over a trip's page.
private enum class TripOver { Edit, Delete, NewItem }

// The trip that shows, and where it leads.
internal class OpenTrip(
    val trip: Trip,
    data: TravelData,
    val reload: () -> Unit,
    val onOther: (String) -> Unit,
    val onBack: () -> Unit
) {
    val home = data.home
    val receipts = data.receipts.filter { it.tripId == trip.id }.sortedByDescending { it.addedAt }
    val also = alsoNow(data.trips, trip, today())
}

// What a trip's page opens.
@Stable
private class TripOpens {
    var over by mutableStateOf<TripOver?>(null)
    var receipt by mutableStateOf<String?>(null)
    var item by mutableStateOf<PlanItem?>(null)
}

@Composable
private fun rememberTripAttach(hub: Hub, t: OpenTrip, onBusy: (Int) -> Unit) =
    rememberAttach(hub, onBusy, send = { name, mime, bytes ->
        if (hub.readOnly) {
            hub.notify(READ_ONLY_SENT)
            null
        } else {
            hub.travel.addReceipt(t.trip.id, name, mime, bytes)
                .onFailure { hub.notify("Could not add $name") }.getOrNull()
        }
    }, scan = true) { t.reload() }

internal fun Hub.askAbout(t: OpenTrip) =
    askCodex(tripAsk(t.trip, t.receipts, t.home), if (tripKind(t.trip) == "work") "work" else "personal")

// One trip: its name and days over its plan, checklist, receipts and notes.
@Composable
internal fun TripView(hub: Hub, t: OpenTrip) {
    val trip = t.trip
    var tab by rememberSaveable(trip.id) { mutableStateOf(TripTab.Plan) }
    BackHandler(onBack = t.onBack)
    val ctx = LocalContext.current
    var uploading by remember { mutableIntStateOf(0) }
    val opens = remember { TripOpens() }
    val attach = rememberTripAttach(hub, t) { uploading += it }
    val view = { url: String ->
        if (runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }.isFailure) {
            hub.notify("No app to open it")
        }
    }
    val add = { opens.over = TripOver.NewItem }
    Column(Modifier.fillMaxSize()) {
        WhereHeader(null, "Travel", t.onBack) {
            RoundMenu("plus", "Add") { close -> TripAdd(attach, add, close) }
            RoundMore { close -> TripMenu(hub, t, view, close) { opens.over = it } }
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            LargeTitle(trip.name)
            val dates = tripWhen(trip, today())
            if (dates.isNotEmpty()) PageLine(dates, Modifier.padding(bottom = Tokens.sp4))
            PageTabs(TABS, tab.name) { tab = TripTab.valueOf(it) }
            key(trip.id) {
                when (tab) {
                    TripTab.Plan -> Plan(hub, t, add) { opens.item = it }
                    TripTab.Checklist -> Checklist(hub, t)
                    TripTab.Receipts -> ReceiptList(t.receipts, uploading, attach.takePhoto) { opens.receipt = it }
                    TripTab.Notes -> Notes(hub, trip, t.reload)
                }
            }
            Spacer(Modifier.padding(bottom = Tokens.sp16))
        }
    }
    TripSheets(hub, t, opens, view)
}

@Composable
private fun TripAdd(attach: Attach, onItem: () -> Unit, close: () -> Unit) {
    MenuItem("Add to the plan", "calendar", {
        close()
        onItem()
    })
    MenuSeparator()
    CaptureItems(attach, close)
}

@Composable
private fun TripSheets(hub: Hub, t: OpenTrip, opens: TripOpens, view: (String) -> Unit) {
    t.receipts.firstOrNull { it.id == opens.receipt }?.let { r ->
        ReceiptSheet(hub, r, onOpen = {
            view(hub.travel.fileLink(r.id))
        }, onDismiss = { opens.receipt = null }, onSaved = t.reload)
    }
    opens.item?.let { PlanItemSheet(hub, t.trip, it, today(), onDismiss = { opens.item = null }, onSaved = t.reload) }
    opens.over?.let { TripOverlay(hub, t.trip, it, t.reload, onDelete = t.onBack) { opens.over = null } }
}

@Composable
private fun TripOverlay(
    hub: Hub,
    trip: Trip,
    over: TripOver,
    reload: () -> Unit,
    onDelete: () -> Unit,
    onDismiss: () -> Unit
) = when (over) {
    TripOver.NewItem -> PlanItemSheet(hub, trip, null, today(), onDismiss, reload)
    TripOver.Edit -> TripSheet(hub, trip, onDismiss) {
        onDismiss()
        reload()
    }
    TripOver.Delete ->
        ConfirmDialog(
            "Delete ${trip.name}?",
            "Its receipts and their files are deleted too.",
            "Delete",
            {
                hub.viewModelScope.launch {
                    if (hub.travelWrite("Could not delete the trip") { travel.deleteTrip(trip.id) }) {
                        onDelete()
                        reload()
                    }
                }
            },
            onDismiss = onDismiss
        )
}

@Composable
private fun TripMenu(
    hub: Hub,
    t: OpenTrip,
    view: (String) -> Unit,
    close: () -> Unit,
    onOver: (TripOver) -> Unit
) {
    val (trip, receipts) = t.trip to t.receipts
    val copyText = rememberCopyText()
    val item = @Composable { text: String, icon: String, danger: Boolean, run: () -> Unit ->
        MenuItem(text, icon, {
            close()
            run()
        }, danger = danger)
    }
    if (!hub.readOnly) {
        item("Ask an agent", "comment", false) { hub.askAbout(t) }
    }
    item("Edit", "edit", false) { onOver(TripOver.Edit) }
    item("Copy summary", "copy", false) { copyText(tripSummary(trip, receipts), "Summary") }
    if (receipts.isNotEmpty()) {
        item("Export receipts", "cloud-download", false) { view(hub.travel.exportLink(trip.id)) }
    }
    MenuSeparator()
    item("Delete", "trash", true) { onOver(TripOver.Delete) }
}

private fun tripSummary(trip: Trip, receipts: List<Receipt>): String {
    val lines = receipts.map {
        val facts = listOf(receiptMeta(it), receiptAmount(it)).filter { m -> m.isNotEmpty() }
        "- ${facts.joinToString(" · ")} ${it.merchant}".trim()
    }
    val total = "Total: ${totalsText(receipts).ifEmpty { "none" }}"
    return (listOf("${trip.name} (${tripDates(trip)})") + lines + total).joinToString("\n")
}
