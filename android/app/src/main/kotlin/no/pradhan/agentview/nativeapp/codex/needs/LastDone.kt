package no.pradhan.agentview.nativeapp.codex.needs

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.codex.overview.sentence
import no.pradhan.agentview.nativeapp.codex.overview.shortPerson
import no.pradhan.agentview.nativeapp.codex.same.missedLine
import no.pradhan.agentview.nativeapp.codex.Row as HubRow

// What a card's button did, or why it did not. about is the request that was not answered, whose own card says so too.
internal data class DoneLine(
    val text: String,
    val at: Long,
    val undo: (() -> Unit)? = null,
    val wrong: Boolean = false,
    val about: String? = null,
    val undoable: () -> Boolean = { true }
)

// What you did last on the page of something that needs you, which says it in place of its buttons. Elsewhere the
// message at the foot says it.
internal class LastDone(private val now: () -> Long = System::currentTimeMillis) {
    // Such a page is on screen.
    var open = false

    var line by mutableStateOf<DoneLine?>(null)
        private set

    fun say(text: String, undo: (() -> Unit)? = null, undoable: () -> Boolean = { true }) {
        line = DoneLine(text, now(), undo, undoable = undoable)
    }

    // False when no such page is there to say it.
    fun wrong(why: String, row: HubRow? = null): Boolean {
        val text = if (row == null) why else "${shortPerson(row)}: $why"
        if (open) line = DoneLine(text, now(), wrong = true, about = row?.key)
        return open
    }

    // One line for all of them, as each new line takes the place of the one before it.
    fun missed(rows: List<HubRow>): Boolean {
        val text = missedLine(rows.map(::shortPerson))
        if (open) line = DoneLine(text, now(), wrong = true, about = rows.singleOrNull()?.key)
        return open
    }

    // What went wrong before is being sent again.
    fun forgetWrong() {
        if (line?.wrong == true) line = null
    }

    fun takeBack() {
        val undo = line?.undo
        line = null
        undo?.invoke()
    }
}

@Composable
internal fun UndoLine(text: String, onUndo: () -> Unit, modifier: Modifier = Modifier) = Row(
    modifier.fillMaxWidth(),
    verticalAlignment = Alignment.CenterVertically
) {
    Text(sentence(text), Modifier.weight(1f), style = Type.body, color = palette.fgMuted)
    Button("Undo", onUndo, size = ButtonSize.Sm)
}
