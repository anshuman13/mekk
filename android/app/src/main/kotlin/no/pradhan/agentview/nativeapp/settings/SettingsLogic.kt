package no.pradhan.agentview.nativeapp.settings

import no.pradhan.agentview.nativeapp.app.NoticeKind
import no.pradhan.agentview.nativeapp.app.quiet.Quiet
import no.pradhan.agentview.nativeapp.app.quiet.hourText

// The words at the right of the rows in Settings.

fun noticesText(on: Set<NoticeKind>, quiet: Quiet): String {
    val kinds = when (on.size) {
        0 -> return "Off"
        NoticeKind.entries.size -> "On"
        else -> NoticeKind.entries.filter { it in on }.joinToString { it.label }
    }
    return if (quiet.on) "$kinds, quiet ${hourText(quiet.from).take(2)} to ${hourText(quiet.to).take(2)}" else kinds
}
