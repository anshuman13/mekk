package no.pradhan.agentview.nativeapp.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.startUpdate
import no.pradhan.agentview.nativeapp.app.update.UpdateState
import no.pradhan.agentview.nativeapp.codex.needs.stampOf
import no.pradhan.agentview.nativeapp.codex.overview.SyncScan
import no.pradhan.agentview.nativeapp.codex.overview.bad
import no.pradhan.agentview.nativeapp.codex.setup.SetupRow
import no.pradhan.agentview.nativeapp.codex.setup.button
import no.pradhan.agentview.nativeapp.codex.setup.fixLabel
import no.pradhan.agentview.nativeapp.codex.setup.rememberFix
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.select

// Settings, Macs: what runs on the Mac in use, with when it was last read, and the update of this app.

// What Mordin reads, by the name its scans begin with.
private val READS = listOf("Calendar" to "calendar", "Mail" to "gmail", "Slack" to "slack")
private const val MINUTE_MS = 60_000L
private const val HOUR_MINUTES = 60L

// "2 min ago", or when it was once that is an hour ago, as read_ago on the desktop.
internal fun readAgo(at: Long, now: Long): String = when (val n = (now - at) / MINUTE_MS) {
    in Long.MIN_VALUE..0 -> "just now"
    in 1..<HOUR_MINUTES -> "$n min ago"
    else -> stampOf(at, now)
}

private class Read(val at: Long, val bad: Boolean)

private fun readOf(scans: List<SyncScan>, name: String): Read? {
    val of = scans.filter { it.scan.startsWith(name) && !it.missing && it.ok != null }
    return of.mapNotNull { it.ok }.minOrNull()?.let { at -> Read(at, of.any { it.bad }) }
}

@Composable
internal fun MacRuns(hub: Hub, mac: String) {
    val connected by hub.connected.collectAsStateWithLifecycle()
    val scans by hub.codex.state.select { it.scans }
    val error by hub.codex.state.select { it.error }
    WhileStarted(connected) { if (connected) hub.setup.look() }
    val now = System.currentTimeMillis()
    val mordin = @Composable {
        SettingsRow("Mordin", value = if (error.isNullOrEmpty()) "Answers" else "Does not answer")
    }
    val reads = READS.mapNotNull { (label, name) -> readOf(scans, name)?.let { Triple(label, name, it) } }
    val rows = reads.map { (label, name, read) ->
        @Composable {
            val row = hub.setup.rows.orEmpty().firstOrNull { read.bad && it.id.startsWith("scan:$name") }
            if (read.bad) {
                BrokenRead(hub, label, read.at, row, now)
            } else {
                SettingsRow(label, value = readAgo(read.at, now))
            }
        }
    }
    RowGroup("On $mac", listOf(mordin) + rows)
}

@Composable
private fun BrokenRead(hub: Hub, label: String, at: Long, row: SetupRow?, now: Long) {
    val action = row?.button?.takeUnless { hub.readOnly }
    val fix = if (row != null && action != null) rememberFix(hub, row, action) else null
    ListRow(
        label,
        AnnotatedString("Not read since ${stampOf(at, now)}", SpanStyle(color = palette.err)),
        trailing = if (fix != null && action != null) ({ Button(fixLabel(action), fix) }) else null
    )
}

@Composable
internal fun UpdateRows(hub: Hub) {
    val update by hub.update.collectAsStateWithLifecycle()
    val ctx = LocalContext.current
    val version = remember(ctx) {
        runCatching { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName }.getOrNull().orEmpty()
    }
    val row = @Composable { name: String, under: String?, button: String?, main: Boolean ->
        val look = if (main) ButtonVariant.Filled else ButtonVariant.Outlined
        ListRow(name, under, trailing = button?.let { { Button(it, { hub.startUpdate() }, variant = look) } })
    }
    RowGroup("Update", {
        when (val u = update) {
            UpdateState.Hidden -> SettingsRow("Mekk is up to date", value = version)
            UpdateState.Building -> row("The Mac builds an update", "You have $version", null, false)
            is UpdateState.Ready -> row(ready(u.versionName), CLOSES, "Install", true)
            is UpdateState.Confirm -> row(ready(u.versionName), CLOSES, "Install", true)
            is UpdateState.Downloading -> row("Downloading ${u.pct}%", CLOSES, null, false)
            UpdateState.NeedsPermission -> row("Allow installs from Mekk", "Android asks for it once", "Install", true)
            UpdateState.WrongKey -> row("The update failed", "It is signed with another key", null, false)
            is UpdateState.Failed -> row("The update failed", "${u.reason}. $STILL", "Retry", false)
        }
    })
}

private const val CLOSES = "Mekk closes for a moment"
private const val STILL = "The version you have still runs."

private fun ready(version: String?) = "${version ?: "An update"} is ready"
