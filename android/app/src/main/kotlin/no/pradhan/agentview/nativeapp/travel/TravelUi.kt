package no.pradhan.agentview.nativeapp.travel

import androidx.compose.animation.AnimatedContent
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.viewModelScope
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.motionOff
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import io.github.anshuman13.tilework.pushTransition
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.menu.openMenu
import no.pradhan.agentview.nativeapp.chat.composer.Attach
import no.pradhan.agentview.nativeapp.chat.composer.rememberAttach
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import java.time.LocalDate

private const val POLL_MS = 2500L

// Runs a write; a failure is said as failure, both in a notice and to onError.
internal suspend fun Hub.travelWrite(
    failure: String,
    onError: (String) -> Unit = {},
    block: suspend Hub.() -> Unit
): Boolean =
    if (readOnly) {
        notify(READ_ONLY_SENT)
        false
    } else {
        attempt { block() }.onFailure {
            notify(failure)
            onError(failure)
        }.isSuccess
    }

internal fun today() = LocalDate.now().toString()

// What adds a receipt.
@Composable
internal fun CaptureItems(attach: Attach, close: () -> Unit) {
    MenuItem("Take a photo of a receipt", "device-camera", {
        close()
        attach.takePhoto()
    })
    MenuItem("Choose a photo", "file-media", {
        close()
        attach.choosePhoto()
    })
    MenuItem("Add a file", "file", {
        close()
        attach.chooseFile()
    })
}

// The list with what loads it.
private class Trips(val load: Loaded<TravelData>, val reload: () -> Unit) {
    val data get() = load.data
}

// What the page is doing: the open trip, the open forms, the calendar being read and the receipts on their way.
@Stable
private class TravelPlace(private val hub: Hub, open: MutableState<String?>, listed: MutableState<Boolean>) {
    var open by open
    var listed by listed
    var adding by mutableStateOf(false)
    var homing by mutableStateOf(false)
    var finding by mutableStateOf(false)
        private set
    var filing by mutableIntStateOf(0)

    // With no trips the server refuses a receipt, so a picked file waits here until New trip is saved.
    private var held = emptyList<Triple<String, String, ByteArray>>()

    fun shown(data: TravelData?): String? {
        val id = open ?: if (listed || data == null) null else nextTrip(data.trips, today())?.id
        return id?.takeIf { data?.trips?.any { t -> t.id == it } == true }
    }

    fun back() {
        open = null
        listed = true
    }

    fun find(reload: () -> Unit) {
        finding = true
        hub.viewModelScope.launch {
            var found: ScanResult? = null
            if (hub.travelWrite("Could not read the calendar") { found = travel.scan() }) {
                found?.let { hub.notify(scanText(it.added, it.updated)) }
                reload()
            }
            finding = false
        }
    }

    private suspend fun post(trip: String, name: String, mime: String, bytes: ByteArray) =
        hub.travel.addReceipt(trip, name, mime, bytes, slow = true)
            .onFailure { hub.notify("Could not add the receipt") }.getOrNull()

    suspend fun send(data: TravelData?, name: String, mime: String, bytes: ByteArray): String? = when {
        hub.readOnly -> {
            hub.notify(READ_ONLY_SENT)
            null
        }
        data?.trips?.isEmpty() == true -> {
            held = held + Triple(name, mime, bytes)
            adding = true
            null
        }
        else -> post("", name, mime, bytes)
    }

    fun giveUp() {
        adding = false
        held = emptyList()
    }

    // A new trip takes the files that waited for it.
    fun saved(id: String, added: (String) -> Unit) {
        open = id
        val files = held
        giveUp()
        files.forEach { (name, mime, bytes) ->
            filing++
            hub.viewModelScope.launch { try { post(id, name, mime, bytes)?.let(added) } finally { filing-- } }
        }
    }
}

private fun Hub.sayAdded(data: TravelData?, body: String) {
    val r = protocolJson.decodeFromString(Receipt.serializer(), body)
    val trip = data?.trips?.firstOrNull { it.id == r.tripId }?.name ?: "the trip"
    notify("Added to $trip${if (r.read == "failed") ", could not read it" else ""}")
}

// Travel: opens on the current or next trip until Back shows the list of trips.
@Composable
fun TravelScreen(hub: Hub) {
    var tick by remember { mutableIntStateOf(0) }
    val (load, reload) = rememberLoad(tick) { hub.travel.travel() }
    val data = load.data
    val reading = data?.receipts?.any { it.read == "pending" } == true
    WhileStarted(reading) {
        while (reading) {
            delay(POLL_MS)
            reload()
        }
    }
    val open = rememberSaveable { mutableStateOf<String?>(null) }
    val listed = rememberSaveable { mutableStateOf(false) }
    val place = remember { TravelPlace(hub, open, listed) }
    val shown = place.shown(data)
    TellPage { travelText(data?.trips.orEmpty(), shown) }
    val added = { body: String ->
        hub.sayAdded(data, body)
        reload()
    }
    val attach = rememberAttach(hub, { place.filing += it }, send = { name, mime, bytes ->
        place.send(data, name, mime, bytes)
    }, scan = true, onPath = added)
    val still = motionOff()
    // The trip pushes in from the right over the list and slides back out on back, like McpScreen.
    AnimatedContent(shown, Modifier.fillMaxSize(), transitionSpec = { pushTransition(still) }, label = "trip") { key ->
        val trip = data?.trips?.firstOrNull { it.id == key }
        if (trip != null) {
            TripView(hub, OpenTrip(trip, data, reload, { place.open = it }, place::back))
        } else {
            TripsPage(hub, Trips(load, reload), place, attach)
        }
    }
    if (place.homing) HomeSheet(hub, data?.home.orEmpty(), { place.homing = false }, reload)
    if (place.adding) {
        TripSheet(hub, null, onDismiss = place::giveUp) { id ->
            place.saved(id, added)
            tick++
        }
    }
}

@Composable
private fun TripsPage(hub: Hub, trips: Trips, place: TravelPlace, attach: Attach) = Column(Modifier.fillMaxSize()) {
    val data = trips.data
    val find = { place.find(trips.reload) }
    val actions: (@Composable RowScope.() -> Unit)? = if (data == null) {
        null
    } else {
        {
            RoundAction("plus", "New trip", { place.adding = true })
            RoundMore { close -> ListMenu(hub, place, attach, find, close) }
        }
    }
    FloatingHeader(onMenu = hub::openMenu, shown = { 1f }, actions = actions)
    when {
        data == null -> LoadState("the trips", trips.load, trips.reload)
        data.trips.isEmpty() -> {
            LargeTitle("Travel")
            NoTrips(place.finding, find)
        }
        else -> TripList(data, place.filing) { place.open = it }
    }
}

@Composable
private fun NoTrips(finding: Boolean, onFind: () -> Unit) = EmptyState(
    "No trips yet",
    hint = "Mekk finds flights, trains and hotels in your calendar.",
    icon = TRIP_ICON,
    small = false,
    action = { Button("Find in calendar", onFind, variant = ButtonVariant.Filled, enabled = !finding) }
)

@Composable
private fun ColumnScope.ListMenu(
    hub: Hub,
    place: TravelPlace,
    attach: Attach,
    onFind: () -> Unit,
    close: () -> Unit
) {
    MenuItem(if (place.finding) "Reading the calendar" else "Find in calendar", "calendar", {
        close()
        onFind()
    }, enabled = !place.finding)
    if (!hub.readOnly) {
        MenuItem("Home address", "home", {
            close()
            place.homing = true
        })
    }
    MenuSeparator()
    CaptureItems(attach, close)
}

// The trips under way, the coming ones, those without days, and the past ones behind a line.
@Composable
private fun TripList(data: TravelData, filing: Int, onOpen: (String) -> Unit) {
    val day = today()
    val byState = sortTrips(data.trips, day).groupBy { tripState(it, day) }
    val past = byState["past"].orEmpty()
    var showPast by rememberSaveable { mutableStateOf(false) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        item(key = "title") {
            LargeTitle("Travel")
            if (filing > 0) HintLine("Adding ${plural(filing, "receipt")}")
        }
        val groups = listOf("Now" to "now", "Coming" to "upcoming", "No days yet" to "")
            .map { (label, state) -> label to byState[state].orEmpty() }.filter { it.second.isNotEmpty() }
        groups.forEachIndexed { i, (label, trips) -> tripGroup(label, trips, i == 0, onOpen) }
        if (past.isEmpty()) return@LazyColumn
        if (showPast) {
            tripGroup("Past", past, groups.isEmpty(), onOpen)
        } else {
            item(key = "past") {
                MoreRow("Show ${plural(past.size, "past trip")}", { showPast = true }, start = Tokens.listPad)
            }
        }
    }
}

private fun LazyListScope.tripGroup(label: String, trips: List<Trip>, first: Boolean, onOpen: (String) -> Unit) {
    item(key = "group-$label") { GroupName(label, first, Tokens.listPad) }
    items(trips, key = { it.id }) { TripRow(it) { onOpen(it.id) } }
}

internal const val TRIP_ICON = "briefcase"

@Composable
internal fun TripRow(t: Trip, onOpen: () -> Unit) = ListRow(
    t.name,
    tripDates(t).ifEmpty { null },
    leading = { TileworkIcon(TRIP_ICON, null, Tokens.icon, tint = palette.fgMuted) },
    dense = true,
    onClick = onOpen
)
