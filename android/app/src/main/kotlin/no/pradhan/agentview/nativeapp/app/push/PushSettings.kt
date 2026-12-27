package no.pradhan.agentview.nativeapp.app.push

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Toggle
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.settings.GroupHint
import no.pradhan.agentview.nativeapp.settings.RowGroup
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import org.unifiedpush.android.connector.UnifiedPush

private const val NTFY_PAGE = "https://f-droid.org/packages/io.heckel.ntfy/"
private const val NTFY = "io.heckel.ntfy"

// What Settings says of the pushes that arrive with the app closed. The ntfy server is checked only while it shows.
@Composable
internal fun rememberPushRow(hub: Hub, macName: String): PushRow {
    val push = hub.push
    val state by push.state.collectAsStateWithLifecycle()
    val reaches by push.phoneReaches.collectAsStateWithLifecycle()
    val origin by hub.origin.collectAsStateWithLifecycle()
    var installed by remember { mutableStateOf(push.installed()) }
    WhileStarted(state.keys, origin) {
        installed = push.installed()
        push.check()
    }
    return pushRow(state, installed, origin, macName, reaches)
}

// Settings, When Mekk is closed: the switch, or what is wrong with ntfy and the button that helps.
@Composable
internal fun PushSettings(hub: Hub, macName: String) {
    val row = rememberPushRow(hub, macName)
    val activity = LocalActivity.current
    val press = { tap: PushTap -> hub.tapPush(tap, activity) }
    val on = row.tap == PushTap.TurnOff
    if (on || row.value == "Off") {
        val toggle = Toggle(on, enabled = !hub.readOnly) { press(row.tap) }
        RowGroup(null, { ListRow("Send notifications", "Through your own ntfy server", toggle = toggle) })
        row.line?.let { GroupHint(it) }
        return
    }
    when (row.tap) {
        PushTap.Install, PushTap.TurnOn -> RowGroup(null, { Fault(row.value, row.line, "Set up") { press(row.tap) } })
        PushTap.Renew, PushTap.Send -> RowGroup(null, { Fault(row.value, row.line, "Retry") { press(row.tap) } })
        PushTap.OtherServer -> RowGroup(
            null,
            { Fault("ntfy uses another server", row.line, "Open ntfy") { activity?.openNtfy() } },
            { ListRow("Retry", onClick = { press(PushTap.Renew) }) }
        )
        else -> RowGroup(null, { ListRow(row.value) })
    }
}

@Composable
private fun Fault(what: String, line: String?, button: String, onPress: () -> Unit) =
    ListRow(what, line, trailing = { Button(button, onPress) })

private fun Hub.tapPush(tap: PushTap, activity: Activity?) {
    if (activity == null || (tap != PushTap.Install && !writes.allowed())) return
    when (tap) {
        PushTap.Install -> activity.openNtfyPage()
        PushTap.TurnOn -> UnifiedPush.tryUseDefaultDistributor(activity) { picked -> if (picked) push.turnOn() }
        PushTap.TurnOff -> push.turnOff()
        PushTap.Renew -> push.renew()
        PushTap.Send -> push.sendSoon()
        else -> Unit
    }
}

private fun Context.openNtfy() {
    val app = packageManager.getLaunchIntentForPackage(NTFY) ?: return openNtfyPage()
    runCatching { startActivity(app) }
}

private fun Context.openNtfyPage() {
    runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(NTFY_PAGE))) }
}
