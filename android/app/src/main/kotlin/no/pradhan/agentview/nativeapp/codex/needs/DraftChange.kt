package no.pradhan.agentview.nativeapp.codex.needs

import androidx.compose.runtime.mutableStateMapOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import no.pradhan.agentview.nativeapp.chat.transcript.Working
import no.pradhan.agentview.nativeapp.codex.CodexStore
import no.pradhan.agentview.nativeapp.codex.ReplyEdit
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.SendTo
import no.pradhan.agentview.nativeapp.codex.errorLine
import no.pradhan.agentview.nativeapp.codex.replyDrafts
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson

private const val NO_CHANGE = "Mordin could not change this draft."

// The drafted reply that is shown.
internal data class OpenDraft(val row: Row, val reply: ReplyEdit)

@Serializable
private class DraftAnswer(val kind: String, val draft: String = "", val note: String = "")

private sealed interface ChangeStep {
    data object Working : ChangeStep

    // note is what changed, true as long as the task has this draft.
    data class Changed(val note: String, val draft: String) : ChangeStep

    data class Failed(val why: String) : ChangeStep
}

// Changes a draft as you say. ask is POST /draft/change with the task, its draft and the text.
internal class DraftChange(
    private val scope: CoroutineScope,
    private val store: CodexStore,
    private val allowed: () -> Boolean,
    private val ask: suspend (Row, String, String) -> String,
    private val now: () -> Long = System::currentTimeMillis
) {
    private val steps = mutableStateMapOf<String, ChangeStep>()
    private val changed = HashSet<String>()

    fun works(key: String) = steps[key] == ChangeStep.Working

    fun wasChanged(key: String) = key in changed

    fun failure(key: String) = (steps[key] as? ChangeStep.Failed)?.why

    // The line under the card's title: that it is being changed, or what changed.
    fun line(row: Row): String? = when (val s = steps[row.key]) {
        ChangeStep.Working -> "Changing the draft…"
        is ChangeStep.Changed -> s.note.takeIf { row.draft == s.draft }
        else -> null
    }

    fun forget(key: String) {
        if (!works(key)) steps.remove(key)
    }

    // done gets where the text goes when it is not about the draft, else null. It does not run after a failure, so the
    // text stays in the box.
    fun write(to: OpenDraft, text: String, done: (SendTo?) -> Unit) {
        val key = to.row.key
        if (to.reply.busy || !allowed()) return
        val draft = to.reply.text(to.row).trim()
        to.reply.rest()
        steps[key] = ChangeStep.Working
        scope.launch {
            attempt { protocolJson.decodeFromString<DraftAnswer>(ask(to.row, draft, text)) }
                .onSuccess { take(to, it, done) }
                .onFailure { steps[key] = ChangeStep.Failed(errorLine(it, NO_CHANGE, now())) }
        }
    }

    private fun take(to: OpenDraft, answer: DraftAnswer, done: (SendTo?) -> Unit) {
        val key = to.row.key
        val other = when (answer.kind) {
            "question" -> SendTo.Thread
            "task" -> SendTo.Task
            else -> null
        }
        when {
            other != null -> {
                steps.remove(key)
                done(other)
            }
            answer.kind == "changed" && answer.draft.isNotBlank() && save(to, answer.draft) -> {
                changed += key
                steps[key] = ChangeStep.Changed(answer.note, answer.draft)
                done(null)
            }
            else -> steps[key] = ChangeStep.Failed(NO_CHANGE)
        }
    }

    private fun save(to: OpenDraft, draft: String): Boolean {
        val row = store.current(to.row)
        if (replyDrafts(row).isEmpty() || !store.update(row, draftPatch(row, to.reply.pick, draft))) return false
        to.reply.pick = 0
        return true
    }
}

// The task's draft is always its first reply, so a changed one of the others moves there.
internal fun draftPatch(row: Row, pick: Int, draft: String): Map<String, Any?> {
    val drafts = replyDrafts(row)
    val picked = drafts.getOrNull(pick)
    if (pick == 0 || picked == null) return mapOf("draft" to draft)
    val list = listOf(picked.copy(draft = draft)) + (drafts - picked)
    val json = JsonArray(
        list.map {
            buildJsonObject {
                put("label", JsonPrimitive(it.label))
                put("draft", JsonPrimitive(it.draft))
            }
        }
    )
    return mapOf("draft" to draft, "solutions" to json.toString())
}
