package no.pradhan.agentview.nativeapp.ops

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.deployStatus
import no.pradhan.agentview.nativeapp.app.hub.deployVersion
import no.pradhan.agentview.nativeapp.app.hub.fixMain
import no.pradhan.agentview.nativeapp.app.hub.newChat
import no.pradhan.agentview.nativeapp.app.hub.rollbackDeploy
import no.pradhan.agentview.nativeapp.app.hub.runDeploy
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.loadErrorText

// How often the page is read while a deploy or checks run, and else.
private const val SOON_MS = 10_000L
private const val LATER_MS = 60_000L

// How many times it is read soon after a deploy was sent, which GitHub may not list yet.
private const val AFTER_SEND = 3

data class DeployAsk(
    val title: String,
    val detail: String,
    val action: String,
    val careful: Boolean = false,
    val run: () -> Unit
)

// What Going live and the page of a place know of the deploys of one app, and what happens between a press and a
// deploy.
@Stable
class DeployFlow(internal val hub: Hub, private val chat: String, val app: String, private val scope: CoroutineScope) {
    private val kept = hub.deployKept
    var status by mutableStateOf(kept.status.takeIf { kept.chat == chat && kept.app == app })
        private set
    var error by mutableStateOf("")
        private set

    // What a press does now, null when nothing.
    var doing by mutableStateOf<String?>(null)
        private set

    // Why the last press did nothing, until the next one.
    var refused by mutableStateOf<String?>(null)
        private set

    // The place where no version was put back, which can be asked again.
    var notBack by mutableStateOf<String?>(null)
        private set
    var ask by mutableStateOf<DeployAsk?>(null)
    private var sent by mutableIntStateOf(0)
    internal var turn by mutableIntStateOf(0)
        private set

    // One press at a time.
    val idle get() = doing == null && sent == 0 && ask == null

    // The line under the title while a press works.
    val said get() = doing ?: SENDING.takeIf { sent > 0 }

    fun reload() {
        turn++
    }

    internal suspend fun keepReading() {
        while (true) {
            read()
            delay(if (sent > 0 || status?.moves == true) SOON_MS else LATER_MS)
        }
    }

    private suspend fun read() {
        attempt { hub.deployStatus(app) }.onSuccess {
            status = it
            error = ""
        }.onFailure {
            error = loadErrorText(it.message?.ifEmpty { null } ?: "Request failed")
            // What it said last stays, unless the folder has no places.
            if (withoutDeployFile(error) != null) status = null
        }
        sent = if (status?.envs.orEmpty().any { it.running != null }) 0 else maxOf(0, sent - 1)
        kept.chat = chat
        kept.app = app
        kept.status = status
    }

    // A press takes away why the last one did nothing.
    private fun press() {
        refused = null
        notBack = null
    }

    fun refresh() {
        press()
        reload()
    }

    // The page shows why, over what is new since it was read.
    private fun refuse(why: String) {
        refused = why
        reload()
    }

    // Asks the server what would go out, main when `ref` is empty, and then the user.
    fun look(env: DeployEnv, ref: String = "") {
        val s = status?.takeIf { idle } ?: return
        press()
        doing = "Asking GitHub what goes out…"
        scope.launch {
            val got = attempt { hub.deployVersion(s.app, env.name, ref, s.head.sha) }
            doing = null
            got.onSuccess { v ->
                ask = DeployAsk(v.question, v.detail, v.action, v.careful) {
                    send { hub.runDeploy(s.app, env.name, v, it) }
                }
            }.onFailure { refuse(loadErrorText(it.message.orEmpty())) }
        }
    }

    fun askPutBack(env: DeployEnv, now: Long) {
        val s = status?.takeIf { idle } ?: return
        val to = env.rollbackTo?.sha.orEmpty()
        press()
        val question = "${putBackLabel(env, now)} on ${env.words}?"
        ask = DeployAsk(question, putBackDetail(env, now), "Put it back", careful = true) {
            send(back = env.name) { hub.rollbackDeploy(s.app, env.name, to, it) }
        }
    }

    private fun send(back: String? = null, start: (done: (Boolean, String?) -> Unit) -> Unit) {
        if (doing != null) return
        doing = SENDING
        start { ok, why ->
            doing = null
            if (ok) {
                sent = AFTER_SEND
                reload()
            } else if (why != null) {
                notBack = back
                refuse(if (back != null) "$NOT_BACK ${why.removePrefix(NOT_BACK).trim()}" else why)
            }
        }
    }

    // A chat to repair the failed checks, in a folder of its own. What to ask waits in its box.
    fun fix() {
        val s = status?.takeIf { idle } ?: return
        press()
        doing = "Making a folder for the fix…"
        hub.fixMain(s.app) { chat ->
            doing = null
            chat?.let { hub.newChat(cwd = it.cwd, draft = it.text) }
        }
    }

    fun act(does: LiveAct) = when (does) {
        LiveAct.DEPLOY -> status?.liveEnv?.let { look(it) } ?: Unit
        LiveAct.FIX -> fix()
    }

    private companion object {
        const val SENDING = "Sending…"
        const val NOT_BACK = "Nothing was put back."
    }
}

// Read again by itself while the page shows.
@Composable
fun rememberDeployFlow(hub: Hub, chat: String, app: String): DeployFlow {
    val scope = rememberCoroutineScope()
    val flow = remember(chat, app) { DeployFlow(hub, chat, app, scope) }
    WhileStarted(flow, flow.turn) { flow.keepReading() }
    return flow
}
