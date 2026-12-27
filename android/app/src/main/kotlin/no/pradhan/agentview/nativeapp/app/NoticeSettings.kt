package no.pradhan.agentview.nativeapp.app

import android.content.Context
import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Toggle
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.setNotice
import no.pradhan.agentview.nativeapp.app.quiet.HOURS
import no.pradhan.agentview.nativeapp.app.quiet.hourText
import no.pradhan.agentview.nativeapp.app.quiet.quietOf
import no.pradhan.agentview.nativeapp.app.quiet.setQuiet
import no.pradhan.agentview.nativeapp.app.quiet.syncQuiet
import no.pradhan.agentview.nativeapp.ui.WhileStarted

// How often a Mac is asked again while a device still has the old hours.
private const val LOOK_AGAIN_MS = 4_000L

private val ABOUT = mapOf(
    NoticeKind.Approval to "A question, a plan or a request",
    NoticeKind.Finished to "A chat or a build is done",
    NoticeKind.Failed to "Something stopped by itself"
)

// Settings, Notifications: a switch per kind, the way to Android's own page and the hours of the night. A switch shows
// what Android has for its channel, so the two always say the same.
@Composable
internal fun NoticeSettings(hub: Hub) {
    val on by hub.noticesOn.collectAsStateWithLifecycle()
    val granted by hub.granted.collectAsStateWithLifecycle()
    val ctx = LocalContext.current
    Column {
        if (!granted) {
            Banner(
                "Notifications are turned off in Android",
                Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
                status = Status.Warn,
                action = "Allow",
                onAction = { hub.wantsPermission.tryEmit(Unit) }
            )
        }
        SectionHeader("On this phone")
        NoticeKind.entries.forEach { k ->
            ListRow(k.label, ABOUT[k], toggle = Toggle(k in on) { if (!hub.setNotice(k, it)) ctx.openChannel(k) })
        }
        SettingsRow(
            "Sound and vibration",
            value = "In Android",
            onClick = {
                ctx.startActivity(
                    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName)
                )
            }
        )
        NightRows(hub)
    }
}

@Composable
private fun NightRows(hub: Hub) {
    val store = remember { quietOf(hub.app) }
    val quiet by store.now.collectAsStateWithLifecycle()
    val waits by store.waits.collectAsStateWithLifecycle()
    val connected by hub.connected.collectAsStateWithLifecycle()
    WhileStarted(connected) {
        while (connected) {
            hub.syncQuiet()
            delay(LOOK_AGAIN_MS)
            store.waits.first { it.isNotEmpty() }
        }
    }
    SectionHeader("Night")
    ListRow(
        "Quiet nights",
        "On your phone and your Macs",
        toggle = Toggle(quiet.on) { on -> hub.setQuiet { it.copy(on = on) } }
    )
    if (quiet.on) {
        HourSetting("From", quiet.from, quiet.to) { h -> hub.setQuiet { it.copy(from = h) } }
        HourSetting("To", quiet.to, quiet.from, "One message then says what waits for you") { h ->
            hub.setQuiet { it.copy(to = h) }
        }
        ListRow(
            "Ring when a chat needs you or fails",
            toggle = Toggle(quiet.ring) { on -> hub.setQuiet { it.copy(ring = on) } }
        )
    }
    if (waits.isNotEmpty()) {
        Text(
            waits,
            Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
            style = Type.meta,
            color = palette.fgMuted
        )
    }
}

// The night can't end at the hour it begins.
@Composable
private fun HourSetting(label: String, hour: Int, other: Int, hint: String? = null, onPick: (Int) -> Unit) {
    val hours = HOURS.map { "$it" to hourText(it) }
    ChoiceSetting(label, hours, "$hour", under = hint, off = "$other") { onPick(it.toInt()) }
}

private fun Context.openChannel(k: NoticeKind) = startActivity(
    Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
        .putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
        .putExtra(Settings.EXTRA_CHANNEL_ID, k.channel)
)

// A setting's row with a muted line under it.
@Composable
internal fun HintedRow(label: String, value: String, hint: String?, onClick: (() -> Unit)?) = Column {
    SettingsRow(label, value = value, onClick = onClick)
    if (hint != null) {
        Text(
            hint,
            Modifier.padding(horizontal = Tokens.listPad),
            style = Type.meta,
            color = palette.fgMuted
        )
    }
}

// As at the end of a SettingsRow.
@Composable
private fun ValueEnd(value: String) = Row(
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp6),
    verticalAlignment = Alignment.CenterVertically
) {
    Text(value, style = Type.body, color = palette.fgMuted)
    TileworkIcon("chevron-right", null, Tokens.icon, tint = palette.fgMuted)
}

// A setting with a few choices: the row shows the current one and a tap opens them all in a menu.
// The hint is a muted line under it, `under` a short one in the row, and `off` a choice that can't be picked.
@Composable
internal fun ChoiceSetting(
    label: String,
    choices: List<Pair<String, String>>,
    current: String,
    hint: String? = null,
    under: String? = null,
    off: String? = null,
    onPick: (String) -> Unit
) {
    var open by remember { mutableStateOf(false) }
    Box {
        val value = choices.firstOrNull { it.first == current }?.second.orEmpty()
        if (under == null) {
            HintedRow(label, value, hint) { open = true }
        } else {
            ListRow(label, under, trailing = { ValueEnd(value) }, onClick = { open = true })
        }
        Box(Modifier.align(Alignment.BottomEnd).padding(end = Tokens.listPad)) {
            Menu(open, { open = false }) {
                choices.forEach { (value, text) ->
                    MenuItem(text, "", {
                        open = false
                        onPick(value)
                    }, enabled = value != off, checked = value == current)
                }
            }
        }
    }
}
