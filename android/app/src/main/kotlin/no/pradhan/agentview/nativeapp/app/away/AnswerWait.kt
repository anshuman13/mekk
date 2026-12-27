package no.pradhan.agentview.nativeapp.app.away

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.mordinMac
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.settings.usedMac

// Why you can't answer a request now, null when you can. mordins: the answer goes to Mordin.
@Composable
internal fun rememberAnswerWait(hub: Hub, mordins: Boolean = false): String? {
    val away by hub.shell.away.collectAsStateWithLifecycle()
    val used = usedMac(hub)
    return when (away) {
        Away.No -> null
        Away.Network -> answerLine(null)
        Away.Mac -> answerLine(used)
        Away.Mordin -> if (mordins) answerLine(hub.mordinMac()) else null
    }
}

// Under the buttons it turns off.
@Composable
internal fun AnswerWait(why: String?) {
    if (why != null) Text(why, style = Type.subheadline, color = palette.fgMuted)
}
