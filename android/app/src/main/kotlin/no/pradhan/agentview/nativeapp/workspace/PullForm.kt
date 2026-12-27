package no.pradhan.agentview.nativeapp.workspace

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.viewModelScope
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.openNewPull
import no.pradhan.agentview.nativeapp.app.hub.pullText
import no.pradhan.agentview.nativeapp.app.menu.CHANGES_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.loadErrorText

// shared/protocol.ts PullText and OpenedPull.
@Serializable
data class PullText(val title: String = "", val body: String = "", val branch: String = "", val base: String = "")

@Serializable
data class OpenedPull(val pr: Int? = null, val why: String = "", val signin: Boolean = false)

// The form as it is saved. `wrote` is what the server put in the fields: a field with something else is the user's.
@Serializable
data class PullWords(
    val branch: String = "",
    val base: String = "",
    val title: String = "",
    val body: String = "",
    val wrote: PullText = PullText(),
    val open: Boolean = false
)

// The new pull request of a chat. It stays after Cancel and a refusal, until the pull request is open.
class PullDraft(kept: String?, private val keep: (String) -> Unit) {
    private var held by mutableStateOf(
        kept?.let { runCatching { protocolJson.decodeFromString<PullWords>(it) }.getOrNull() } ?: PullWords()
    )
    var words: PullWords
        get() = held
        private set(value) {
            held = value
            keep(protocolJson.encodeToString(value))
        }

    // The branch it is being written for.
    var writing by mutableStateOf<String?>(null)
    var sending by mutableStateOf(false)
    var refused by mutableStateOf<OpenedPull?>(null)

    val isWriting get() = writing == words.branch
    val canOpen get() = !sending && words.title.isNotBlank()

    // What was written for another branch does not fit.
    fun show(push: GitPush) {
        val fits = words.branch == push.branch
        if (!fits) refused = null
        words = (if (fits) words else PullWords(push.branch, push.base.orEmpty())).copy(open = true)
    }

    fun close() {
        words = words.copy(open = false)
    }

    fun type(title: String = words.title, body: String = words.body) {
        words = words.copy(title = title, body = body)
    }

    fun fill(text: PullText) {
        val w = words
        if (text.branch != w.branch) return
        val title = w.title == w.wrote.title
        val body = w.body == w.wrote.body
        words = w.copy(
            title = if (title) text.title else w.title,
            body = if (body) text.body else w.body,
            wrote = PullText(if (title) text.title else w.wrote.title, if (body) text.body else w.wrote.body)
        )
    }

    fun opened() {
        words = PullWords()
        refused = null
    }
}

private fun Committing.writePull() {
    val p = draft.pull
    val branch = p.words.branch
    if (p.isWriting) return
    p.writing = branch
    hub.viewModelScope.launch {
        val text = attempt { hub.pullText(chat) }.getOrNull()
        if (p.writing == branch) p.writing = null
        text?.let(p::fill)
    }
}

private fun Committing.openPull() {
    val p = draft.pull
    if (!p.canOpen) return
    p.sending = true
    val words = p.words
    var said = OpenedPull()
    hub.writes.run("The pull request was not opened", {
        said = attempt { hub.openNewPull(chat, words) }.getOrElse {
            OpenedPull(why = loadErrorText(it.message?.ifEmpty { null } ?: "Request failed").trimEnd('.'))
        }
    }) { sent ->
        p.sending = false
        val number = said.pr
        if (number != null) {
            // Not when you went elsewhere meanwhile.
            val here = p.words.open && hub.history.value.top.route == CHANGES_ROUTE &&
                hub.store.state.value.shownId == chat
            p.opened()
            hub.pullCache.list = null
            if (here) hub.go(Place(PULLS_ROUTE, number.toString()))
        } else if (sent) {
            p.refused = said
        }
        // It can be merged or open by now.
        reload()
    }
}

// The form of a new pull request, in the place of the box, the commit and the files. The server writes the title and
// the text from the chat, and opens it.
@Composable
fun PullForm(c: Committing, modifier: Modifier = Modifier) = Column(modifier) {
    val p = c.draft.pull
    val w = p.words
    BackHandler(onBack = p::close)
    LaunchedEffect(w.branch) { c.writePull() }
    SectionHeader("New pull request")
    Column(Modifier.padding(horizontal = Tokens.listPad), verticalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        p.refused?.let { Banner("${it.why}. What you wrote is kept.", status = Status.Err) }
        TextField(
            w.title,
            { p.type(title = it) },
            Modifier.fillMaxWidth(),
            label = "Title",
            singleLine = true,
            enabled = !p.sending
        )
        TextField(
            w.body,
            { p.type(body = it) },
            Modifier.fillMaxWidth(),
            label = "What it does",
            hint = if (p.isWriting) "Writing it from the chat…" else "From ${w.branch} into ${w.base}",
            enabled = !p.sending
        )
    }
    PullButtons(c, p)
}

@Composable
private fun PullButtons(c: Committing, p: PullDraft) = ButtonRow(Modifier.padding(vertical = Tokens.sp8)) {
    val why = p.refused
    if (why?.signin == true) {
        Button("Sign in", { c.act(StepDoes.SIGN_IN) }, variant = ButtonVariant.Filled)
    } else {
        Button(
            if (why == null) "Open it" else "Retry",
            c::openPull,
            variant = if (p.canOpen) ButtonVariant.Filled else ButtonVariant.Outlined,
            enabled = p.canOpen
        )
    }
    Button("Cancel", p::close)
}
