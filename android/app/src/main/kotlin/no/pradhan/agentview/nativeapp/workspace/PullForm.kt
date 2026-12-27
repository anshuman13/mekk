package no.pradhan.agentview.nativeapp.workspace

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.viewModelScope
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.openNewPull
import no.pradhan.agentview.nativeapp.app.hub.pullText
import no.pradhan.agentview.nativeapp.app.hub.pulls.pullPeople
import no.pradhan.agentview.nativeapp.app.menu.CHANGES_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.codex.pageTitle
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.Big
import no.pradhan.agentview.nativeapp.ui.ChipLine
import no.pradhan.agentview.nativeapp.ui.FootRow
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.NamedPress
import no.pradhan.agentview.nativeapp.ui.NoteBox
import no.pradhan.agentview.nativeapp.ui.loadErrorText
import no.pradhan.agentview.nativeapp.ui.rememberLoad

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
    val reviewers: List<String> = emptyList(),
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

    fun ask(name: String) {
        words = words.copy(reviewers = if (name in words.reviewers) words.reviewers - name else words.reviewers + name)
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

// The page of a new pull request. The server writes the title and the text from the session, and opens it.
@Composable
internal fun PullForm(c: Committing, modifier: Modifier = Modifier) = Column(modifier.fillMaxSize()) {
    val p = c.draft.pull
    val w = p.words
    var picking by remember { mutableStateOf(false) }
    BackHandler(onBack = p::close)
    LaunchedEffect(w.branch) { c.writePull() }
    FloatingHeader(onBack = p::close, shown = { 1f }, title = {
        OneLine("New pull request", style = Type.headline, color = palette.fgStrong)
    })
    PullFields(c, p, { picking = true }, Modifier.weight(1f))
    FootRow { Big(if (p.sending) "Opening it" else "Open pull request", c::openPull, on = p.canOpen) }
    if (picking) ReviewersSheet(c, p) { picking = false }
}

@Composable
private fun PullFields(
    c: Committing,
    p: PullDraft,
    onPick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val w = p.words
    Column(modifier.verticalScroll(rememberScrollState())) {
        InlineField(
            w.title,
            { if (!p.sending) p.type(title = it.replace('\n', ' ')) },
            "Title",
            Modifier.fillMaxWidth().padding(horizontal = Tokens.headPad),
            placeholder = "Title",
            style = Type.pageTitle,
            inset = Tokens.sp2
        )
        ChipLine {
            PropChip("${w.base} \u2190 ${w.branch}", icon = "git-pull-request")
            val who = w.reviewers.joinToString().ifEmpty { "Reviewer" }
            PropChip(who, icon = "comment", set = w.reviewers.isNotEmpty(), onClick = onPick)
        }
        p.refused?.let { why ->
            val signIn = NamedPress("Sign in") { c.act(StepDoes.SIGN_IN) }
            NoteBox(
                "mark-failed",
                palette.err,
                "GitHub refused it",
                text = "${why.why}.",
                buttons = listOf(signIn).filter { why.signin }
            )
        }
        InlineField(
            w.body,
            { if (!p.sending) p.type(body = it) },
            "What it does",
            Modifier.fillMaxWidth().padding(horizontal = Tokens.headPad),
            placeholder = if (p.isWriting) "Writing it from the session\u2026" else "What it does"
        )
    }
}

@Composable
private fun ReviewersSheet(c: Committing, p: PullDraft, onDismiss: () -> Unit) =
    Sheet(onDismiss, "Ask for a review", padded = false) {
        val (load, reload) = rememberLoad(c.chat) { c.hub.pullPeople() }
        if (load.data == null) LoadState("the people", load, reload)
        load.data.orEmpty().forEach { name ->
            ChoiceRow(name, checked = name in p.words.reviewers, onClick = { p.ask(name) })
        }
    }
