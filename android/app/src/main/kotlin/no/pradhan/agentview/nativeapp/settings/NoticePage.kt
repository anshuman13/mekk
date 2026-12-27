package no.pradhan.agentview.nativeapp.settings

import android.content.Context
import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Toggle
import io.github.anshuman13.tilework.Tokens
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import no.pradhan.agentview.nativeapp.app.NoticeKind
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.blockedNotices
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
    NoticeKind.Finished to "A session or a build is done",
    NoticeKind.Failed to "Something stopped by itself"
)

// Settings, Notifications: a switch per kind, the way to Android's own page and the hours of the night. A switch shows
// what Android has for its channel, also while Android shows nothing at all: the banner says that.
@Composable
internal fun NoticeSettings(hub: Hub) {
    val on by hub.noticesSet.collectAsStateWithLifecycle()
    val granted by hub.granted.collectAsStateWithLifecycle()
    val blocked = remember(on) { hub.blockedNotices() }
    val ctx = LocalContext.current
    if (!granted) {
        Banner(
            "Notifications are turned off in Android",
            Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
            status = Status.Warn,
            action = "Allow",
            onAction = { hub.wantsPermission.tryEmit(Unit) }
        )
    }
    val kinds = NoticeKind.entries.map { k ->
        @Composable {
            ListRow(k.label, ABOUT[k], toggle = Toggle(k in on) { if (!hub.setNotice(k, it)) ctx.openChannel(k) })
        }
    }
    val sound = @Composable { SettingsRow("Sound and vibration", value = "In Android", onClick = ctx::openNotices) }
    RowGroup(null, kinds + sound)
    NoticeKind.entries.filter { it in blocked }.forEach {
        GroupHint("${it.label} is blocked in Android. Turning it on opens Android’s page for it.")
    }
    NightRows(hub)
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
    val nights = @Composable {
        val toggle = Toggle(quiet.on) { on -> hub.setQuiet { it.copy(on = on) } }
        ListRow("Quiet nights", "On your phone and your Macs", toggle = toggle)
    }
    val hours = listOf<@Composable () -> Unit>(
        { HourSetting("From", quiet.from, quiet.to) { h -> hub.setQuiet { it.copy(from = h) } } },
        {
            HourSetting("To", quiet.to, quiet.from, "One message then says what waits for you") { h ->
                hub.setQuiet { it.copy(to = h) }
            }
        },
        {
            val toggle = Toggle(quiet.ring) { on -> hub.setQuiet { it.copy(ring = on) } }
            ListRow("Ring when a session needs you or fails", toggle = toggle)
        }
    )
    RowGroup("Night", if (quiet.on) listOf(nights) + hours else listOf(nights))
    if (waits.isNotEmpty()) GroupHint(waits)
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

private fun Context.openNotices() = startActivity(
    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
)
