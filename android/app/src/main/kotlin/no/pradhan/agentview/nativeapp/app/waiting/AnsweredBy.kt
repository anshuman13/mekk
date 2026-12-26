package no.pradhan.agentview.nativeapp.app.waiting

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.nullable
import no.pradhan.agentview.nativeapp.app.KeptAnswer
import no.pradhan.agentview.nativeapp.app.NoticeOp
import no.pradhan.agentview.nativeapp.app.NoticeRemote
import no.pradhan.agentview.nativeapp.app.quoted
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson

private const val LONGEST = 60

// How a request that is gone ended, as its Mac remembers it.
@Serializable
data class Answered(val how: String, val text: String = "", val on: String = "Mac")

// An older Mac does not say.
internal suspend fun NoticeRemote.howAnswered(id: String): Answered? =
    attempt { protocolJson.decodeFromString(Answered.serializer().nullable, answered(id)) }.getOrNull()

// Under "Already answered", empty when nobody knows. shared/chat/answeredBy.ts is the same for the Mac;
// shared/fixtures/answered-by.json holds the cases of both.
fun answeredBy(a: Answered?): String = when {
    a == null -> ""
    a.how == "gone" -> "The chat no longer asks."
    a.how == "answered" && a.text.length in 1..LONGEST -> "You chose ${quoted(a.text)} on the ${a.on}."
    else -> "You ${a.how} it on the ${a.on}."
}

// The request is gone because this same answer arrived before, and only the reply to it was lost.
internal fun KeptAnswer.arrivedAs(a: Answered?): Boolean {
    val how = when (op) {
        NoticeOp.ALLOW -> "allowed"
        NoticeOp.DENY -> "denied"
        else -> "answered"
    }
    return a?.on == "phone" && a.how == how
}
