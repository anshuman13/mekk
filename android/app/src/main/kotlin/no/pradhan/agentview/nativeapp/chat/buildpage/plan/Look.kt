package no.pradhan.agentview.nativeapp.chat.buildpage.plan

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import io.github.anshuman13.tilework.ChipRow
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Tabs
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.app.away.keep
import no.pradhan.agentview.nativeapp.app.hub.send
import no.pradhan.agentview.nativeapp.chat.buildpage.Body
import no.pradhan.agentview.nativeapp.chat.buildpage.BuildPage
import no.pradhan.agentview.nativeapp.chat.buildpage.DESKTOP_SHAPE
import no.pradhan.agentview.nativeapp.chat.buildpage.PageShot
import no.pradhan.agentview.nativeapp.chat.buildpage.PageText
import no.pradhan.agentview.nativeapp.chat.buildpage.PartName
import no.pradhan.agentview.nativeapp.chat.buildpage.Shot
import no.pradhan.agentview.nativeapp.chat.buildpage.WriteBar
import no.pradhan.agentview.nativeapp.chat.buildpage.builtName
import no.pradhan.agentview.nativeapp.chat.buildpage.builtScreens
import no.pradhan.agentview.nativeapp.chat.buildpage.statesOf
import no.pradhan.agentview.nativeapp.chat.design.Pin
import no.pradhan.agentview.nativeapp.chat.design.Spot
import no.pradhan.agentview.nativeapp.chat.design.StateMenu
import no.pradhan.agentview.nativeapp.chat.design.isDarkApp
import no.pradhan.agentview.nativeapp.net.BuildPlan
import no.pradhan.agentview.nativeapp.net.BuildScreen
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.net.PlanPart
import no.pradhan.agentview.nativeapp.ops.pulls.close
import no.pradhan.agentview.nativeapp.ui.LargePictures
import no.pradhan.agentview.nativeapp.ui.PictureRow
import no.pradhan.agentview.nativeapp.ui.RowPicture

// A screen in a row of pictures. note: how far it is.
internal class Look(val id: String, val name: String, val shot: Shot, val note: String = "")

internal fun Drawn.look() = Look(screen.id, if (shot.isDrawing) screen.name else "${screen.name} today", shot)

@Composable
private fun AppTabs(app: String, onApp: (String) -> Unit) = Tabs(
    listOf(TabItem("desktop", "Mac"), TabItem(PHONE_APP, "Phone")),
    app,
    onApp,
    Modifier.width(IntrinsicSize.Max),
    pills = true
)

private val Look.app get() = if (shot.phone) PHONE_APP else "desktop"

// The screens, to swipe. With those of both apps you pick whose are shown. A press opens them large.
@Composable
internal fun Looks(page: BuildPage, key: String, looks: List<Look>) = Column {
    val both = looks.distinctBy { it.app }.size > 1
    var app by rememberSaveable(key) { mutableStateOf(PHONE_APP) }
    PartName("How it looks", if (both) ({ AppTabs(app) { app = it } }) else null)
    val shown = if (both) looks.filter { it.app == app } else looks
    ShotRow(page, shown) { page.open(Body.Picture, it.id) }
}

// onOpen: null for pictures that open by themselves.
@Composable
internal fun ShotRow(page: BuildPage, looks: List<Look>, onOpen: ((Look) -> Unit)? = null) {
    val pictures = looks.map { l ->
        RowPicture(l.id, l.name, l.note) { large -> if (large) Large(page, l.shot) else Small(page, l.shot) }
    }
    val edge = Modifier.padding(horizontal = Tokens.listPad)
    val opens = onOpen ?: return PictureRow(pictures, edge, side = Tokens.listPad)
    PictureRow(pictures, edge, side = Tokens.listPad) { start, close -> OpenLook(looks.getOrNull(start), opens, close) }
}

@Composable
private fun OpenLook(look: Look?, open: (Look) -> Unit, close: () -> Unit) {
    val then by rememberUpdatedState {
        look?.let(open)
        close()
    }
    LaunchedEffect(look?.id) { then() }
}

// The top of a phone's screen, and the left part of a wide one.
@Composable
private fun Small(page: BuildPage, shot: Shot) = BoxWithConstraints(Modifier.fillMaxSize().clipToBounds()) {
    val wide = if (shot.phone) maxWidth else maxOf(maxWidth, maxHeight * DESKTOP_SHAPE)
    PageShot(
        page,
        shot,
        Modifier.wrapContentSize(Alignment.TopStart, unbounded = true).width(wide),
        edge = false
    )
}

// All of it. A screen of the desktop is wider than the phone, and a swipe shows the rest of it before the next one.
@Composable
private fun Large(page: BuildPage, shot: Shot, pins: List<Pin> = emptyList(), onSpot: (Spot) -> Unit = {}) =
    BoxWithConstraints(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        val seen = maxWidth
        val wide = if (shot.phone) seen else maxOf(seen, Tokens.pageMax)
        Box(if (shot.phone) Modifier else Modifier.horizontalScroll(rememberScrollState())) {
            val own = Modifier.width(wide)
            PageShot(page, shot, own, whole = true, edge = false, seen = seen, pins = pins, onSpot = onSpot)
        }
    }

// The states a drawing can be shown in.
private fun Drawn.states(): List<String> =
    if (shot.isDrawing) screen.versions.firstOrNull { it.version == screen.version }?.states.orEmpty() else emptyList()

// The pictures of the open feature over its page, from this one on.
@Composable
internal fun LargeShots(page: BuildPage, id: String) {
    val plan = page.plan
    val build = page.build
    if (page.onPlan) {
        if (plan != null) LargePlan(page, plan, id)
    } else if (build != null) {
        LargeBuilt(page, build, id)
    }
}

// The ones of the same app as this.
private fun <T> List<T>.beside(phone: Boolean, shot: (T) -> Shot) = filter { shot(it).phone == phone }

@Composable
private fun LargePlan(page: BuildPage, plan: BuildPlan, id: String) {
    val part = partOfScreen(plan, id) ?: return
    val drawn = remember(page.chat, plan, part.id) {
        val own = part.screens.map { it.id }
        val all = drawnScreens(page.chat, plan).filter { it.screen.id in own }
        all.beside(all.firstOrNull { it.screen.id == id }?.shot?.phone == true) { it.shot }
    }
    val picked = remember { mutableStateMapOf<String, String>() }
    LaunchedEffect(plan) { page.notes.settle() }
    DisposableEffect(part.id) { onDispose { page.notes.keep() } }
    val pictures = drawn.map { d ->
        val shot = d.shot.copy(state = picked[d.screen.id] ?: d.shot.state)
        RowPicture(d.screen.id, d.look().name) {
            val canPoint = d.shot.isDrawing && !page.hub.readOnly && !plan.started
            // Without notes a tap still steps through the drawing.
            val point = { spot: Spot -> if (canPoint) page.notes.tap(part, d.screen, shot.state, spot) }
            Large(page, shot, page.notes.pins(d.screen, shot.state), point)
        }
    }
    val start = drawn.indexOfFirst { it.screen.id == id }
    if (start < 0) return
    LargePictures("Pictures", pictures, start, page::back) { shown ->
        val d = drawn.firstOrNull { it.screen.id == shown.key } ?: return@LargePictures
        States(d.states(), picked[shown.key] ?: d.shot.state) { picked[shown.key] = it }
        if (!d.shot.isDrawing && d.screen.why.isNotEmpty()) PageText(d.screen.why, Type.footnote, palette.fgMuted)
        if (!plan.started) ChangeBar(page, part)
    }
}

@Composable
private fun States(states: List<String>, state: String, onState: (String) -> Unit) {
    if (states.size > 1) ChipRow { StateMenu(states, state, onState) }
}

@Composable
private fun LargeBuilt(page: BuildPage, build: EngineBuild, id: String) {
    val dark = isDarkApp(page.hub)
    val all = remember(build, id, dark) {
        val part = build.screens.firstOrNull { it.id == id }?.part
        val own = builtScreens(page.chat, build, build.screens.filter { it.part == part }, dark)
        own.beside(own.firstOrNull { (s) -> s.id == id }?.second?.phone == true) { it.second }
    }
    val picked = remember { mutableStateMapOf<String, String>() }
    val pictures = all.map { (s, shot) ->
        RowPicture(s.id, builtName(s), if (s.real == null) "" else BUILT) {
            Large(page, shot.copy(state = picked[s.id] ?: shot.state))
        }
    }
    val start = all.indexOfFirst { (s) -> s.id == id }
    if (start < 0) return
    LargePictures("Pictures", pictures, start, page::back) { shown ->
        val (s, shot) = all.firstOrNull { (s) -> s.id == shown.key } ?: return@LargePictures
        States(statesOf(s, shot), picked[s.id] ?: shot.state) { picked[s.id] = it }
    }
}

private const val BUILT = "Built"

internal fun builtLook(s: BuildScreen, shot: Shot) = Look(s.id, builtName(s), shot, if (s.real == null) "" else BUILT)

// What you write goes to the chat, with the spots you pointed at.
@Composable
private fun ChangeBar(page: BuildPage, part: PlanPart) {
    val notes = page.notes
    val spot = notes.writingOn(part)
    val unsent = notes.unsent(part)
    Column {
        if (spot != null) SpotLine(spot, notes::drop)
        val hint = when {
            spot != null -> "What should change at ${spot.n}?"
            unsent > 0 -> "Send ${plural(unsent, "note")}, or add to it"
            else -> "Say what to change here"
        }
        val alone = spot == null && unsent > 0
        WriteBar(page, part.id, hint, alone = alone, typed = notes.typedOn(part)) { text, done ->
            notes.send(part, text, done)
        }
    }
}

// Which spot the box is about, with a way out.
@Composable
private fun SpotLine(spot: SpotNote, onDrop: () -> Unit) = Row(
    Modifier.fillMaxWidth().padding(start = Tokens.headPad, end = Tokens.sp2),
    verticalAlignment = Alignment.CenterVertically
) {
    val at = if (spot.under.isEmpty()) "Note ${spot.n}" else "Note ${spot.n} on \u201c${spot.under}\u201d"
    OneLine(at, Modifier.weight(1f), style = Type.footnote, color = palette.fgMuted)
    IconBtn("close", "Remove this note", onDrop)
}
