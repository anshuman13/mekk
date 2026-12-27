package no.pradhan.agentview.nativeapp.workspace

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.git
import no.pradhan.agentview.nativeapp.app.hub.gitNext
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.slowGit
import no.pradhan.agentview.nativeapp.app.hub.startPush
import no.pradhan.agentview.nativeapp.app.hub.stopPush
import no.pradhan.agentview.nativeapp.app.hub.tellKept
import no.pradhan.agentview.nativeapp.app.hub.undoFiles
import no.pradhan.agentview.nativeapp.app.menu.DEPLOY_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.codex.setup.GITHUB
import no.pradhan.agentview.nativeapp.net.ApiError
import no.pradhan.agentview.nativeapp.net.Reach
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson

enum class CommitBusy(val said: String?) {
    MESSAGE("Writing it from your changes…"),
    COMMIT("Committing…"),
    PULL("Getting the newest…"),
    OTHER(null)
}

// Why a write did not go through, where a dialog says it.
sealed interface CommitStop {
    data class Marked(val marks: ConflictMarks, val anyway: () -> Unit) : CommitStop
    data class Refused(val title: String, val text: String) : CommitStop

    // Your own changes to these files stop a pull.
    data class InTheWay(val files: List<String>) : CommitStop
}

// The commit whose message is in the field, and what stood there before.
data class Amending(val hash: String, val kept: String)

// The commit a chat prepares. It outlives the page, as its message may still be on its way when you leave.
class CommitDraft(text: String, val pull: PullDraft, private val keep: (String) -> Unit) {
    private var typed by mutableStateOf(text)
    var ticks by mutableStateOf(Ticks())
    var busy by mutableStateOf<CommitBusy?>(null)
    var stop by mutableStateOf<CommitStop?>(null)
    var amends by mutableStateOf<Amending?>(null)
        private set

    // The message could not be written.
    var unwritten by mutableStateOf(false)

    var text: String
        get() = typed
        set(value) {
            typed = value
            if (value.isNotEmpty()) unwritten = false
            if (amends == null) keep(value)
        }

    fun amend(last: LastCommit) {
        amends = Amending(last.hash, typed)
        text = last.message.trimEnd()
    }

    fun endAmend() {
        val back = amends?.kept ?: return
        amends = null
        unwritten = false
        text = back
    }

    fun committed(sent: String) {
        ticks = Ticks()
        if (amends != null) endAmend() else if (text == sent) text = ""
    }
}

class CommitDrafts(private val saved: SavedStateHandle) {
    private val all = mutableMapOf<String, CommitDraft>()

    fun of(chat: String) = all.getOrPut(chat) {
        val key = "commit:$chat"
        val form = "pull:$chat"
        val pull = PullDraft(saved[form]) { saved[form] = it }
        CommitDraft(saved.get<String>(key).orEmpty(), pull) { saved[key] = it }
    }
}

private val IN_THE_WAY = Regex("^(Local changes|Untracked files).* block the pull$")

private fun stopOf(title: String, said: String, anyway: (() -> Unit)?): CommitStop? {
    val lines = said.trim().lines()
    val marks = marksIn(said)
    return when {
        marks != null && anyway != null -> CommitStop.Marked(marks, anyway)
        lines.size == 1 -> null
        IN_THE_WAY.find(lines[0])?.groupValues?.get(1) == "Local changes" -> CommitStop.InTheWay(lines.drop(1))
        IN_THE_WAY.matches(lines[0]) ->
            CommitStop.Refused("$title. Move or delete these files", lines.drop(1).joinToString("\n"))
        else -> CommitStop.Refused(title, said.trim())
    }
}

// What the page of a chat's changes shows and does. `reload` reads the files and what comes next again.
class Committing(
    val hub: Hub,
    val chat: String,
    val draft: CommitDraft,
    val next: GitNext,
    val status: GitStatus,
    val reload: () -> Unit,
    // Opens a page in the browser.
    private val link: (String) -> Unit
) {
    // Each changed file once, those in conflict first.
    val rows = changeRows(status.files).sortedBy { !it.file.conflict }
    val tornRows = rows.filter { it.file.conflict }

    // Also those outside the chat's folder.
    private val torn = tornRows.map { it.file.path } + status.outside.conflicts

    // While git waits for conflicts a tick is its own staging.
    val halted = next.operation != null || torn.isNotEmpty()
    val ticks = draft.ticks.all(rows, halted)
    val count = tickedCount(ticks)
    val running = next.push?.takeIf { it.state == "running" }
    val amends = draft.amends != null && !halted

    // Its button is the one that goes on while the last commit is changed.
    val step = if (amends) null else nextStep(next, rows.size, torn.size, Reach.mac)
    val field = if (amends) CommitField.MAIN else commitField(next, rows.size, torn.size, step != null)
    val also = if (amends) null else alsoStep(next, field)

    val nothing = step == null && field == CommitField.HIDDEN && rows.isEmpty()

    // Yours or theirs can be chosen for each place. In a rebase the two sides are swapped, so not there.
    val places = next.operation == "merge" && torn.isNotEmpty() && status.outside.conflicts.isEmpty()

    // What runs now, where the field is not there to say it.
    val doing get() = draft.busy?.said?.takeIf { field == CommitField.HIDDEN }
    val idle get() = draft.busy == null
    val canWrite get() = next.git && idle && !halted && (amends || count > 0)
    val canPull get() = next.remote && idle && !halted && running == null

    // Git goes back on nothing in a file with a conflict, and what a stopped merge staged is not the user's.
    val canUndo = rows.filter { r -> !r.file.conflict && (!isWhole(r) || (!halted && r.file.status != "R")) }

    private fun isWhole(r: ChangeRow) = r.file.staged && !r.half

    private fun run(
        busy: CommitBusy,
        failure: String,
        anyway: (() -> Unit)? = null,
        done: (Boolean) -> Unit = { reload() },
        block: suspend () -> Unit
    ) {
        if (!idle) return
        draft.busy = busy
        var stop: CommitStop? = null
        hub.writes.run(failure, {
            attempt { block() }.onFailure { e ->
                if (e !is ApiError) throw e
                stop = stopOf(failure, e.message.orEmpty(), anyway)
                if (stop == null) throw ApiError("$failure: ${e.message}", e.code)
            }
        }) { ok ->
            draft.busy = null
            draft.stop = stop
            done(ok && stop == null)
        }
    }

    // Puts a message in the field, unless something was typed there meanwhile.
    fun write() {
        if (!canWrite) return
        val before = draft.text to draft.amends
        val body = pickedBody(picked(rows, ticks), amends)
        var said: String? = null
        draft.unwritten = false
        run(CommitBusy.MESSAGE, "Not written", done = { ran ->
            if (ran && before == draft.text to draft.amends) {
                draft.text = said ?: draft.text
                draft.unwritten = said == null
            }
        }) {
            said = attempt {
                val reply = protocolJson.parseToJsonElement(hub.slowGit(chat, "commit-message", body)).jsonObject
                reply.getValue("message").jsonPrimitive.content
            }.getOrNull()
        }
    }

    // Without a message it is written first, and the next press commits.
    fun commit(push: Boolean) {
        if (draft.text.isBlank()) write() else commitNow(push, force = false)
    }

    private fun commitNow(push: Boolean, force: Boolean) {
        if (!canWrite) return
        val text = draft.text
        val hash = draft.amends?.hash
        val body = pickedBody(picked(rows, ticks), hash != null) {
            put("message", text)
            put("force", force)
        }
        run(CommitBusy.COMMIT, "Not committed", { commitNow(push, force = true) }, { ok ->
            if (ok) draft.committed(text)
            if (ok && push && next.remote) push(pull = false) else reload()
        }) {
            // A commit an agent made meanwhile would be the one that is changed.
            if (hash != null && hub.gitNext(chat).commits.firstOrNull()?.hash != hash) {
                throw ApiError("there is a newer commit. Cancel, then change that one")
            }
            hub.slowGit(chat, "commit", body)
        }
    }

    private fun push(pull: Boolean) = run(CommitBusy.OTHER, "Not pushed") { hub.startPush(chat, pull) }

    private fun stop() {
        val id = running?.id ?: return
        run(CommitBusy.OTHER, "Not stopped") { hub.stopPush(chat, id) }
    }

    // `keeping` sets your own changes aside for the pull and puts them back.
    fun pull(keeping: Boolean = false) {
        if (!canPull) return
        val route = if (next.unpushed > 0) "pull-merge" else "pull"
        var said: PullReply? = null
        run(CommitBusy.PULL, "Not pulled", done = {
            said?.let {
                val text = pulledText(it, keeping)
                if (it.clash != null) hub.tellKept(chat, text, it.kept) else hub.notify(text)
            }
            reload()
        }) {
            said = attempt {
                protocolJson.decodeFromString<PullReply>(hub.slowGit(chat, route, """{"autostash":$keeping}"""))
            }.getOrElse {
                // The box says so once the files are read.
                if (it is ApiError && it.isConflict) null else throw it
            }
        }
    }

    // Ends what git has stopped in: `continue` goes on with it, `abort` takes it back.
    // `places` first writes the lines that were chosen.
    fun end(how: String, force: Boolean = false, places: Boolean = false) {
        val op = next.operation ?: return
        val failure = if (how == "abort") "Not taken back" else "Not finished"
        run(CommitBusy.OTHER, failure, { end(how, force = true, places) }, { ok ->
            if (ok) draft.ticks = Ticks()
            reload()
        }) {
            try {
                val reply = protocolJson.decodeFromString<PullReply>(
                    hub.slowGit(chat, "$op-$how", """{"force":$force,"places":$places}""")
                )
                if (reply.clash != null) {
                    hub.tellKept(chat, "Your changes clash with it. They are safe in Kept copies.", reply.kept)
                }
            } catch (e: ApiError) {
                if (!e.isConflict) throw e
            }
        }
    }

    // What a button of the box does, but for Abort, which asks first.
    fun act(does: StepDoes) {
        when (does) {
            StepDoes.INIT -> run(CommitBusy.OTHER, "Git was not started") { hub.slowGit(chat, "init") }
            StepDoes.PUSH, StepDoes.PULL_THEN_PUSH -> push(pull = does == StepDoes.PULL_THEN_PUSH)
            StepDoes.STOP -> stop()
            StepDoes.FIX, StepDoes.SOLVE, StepDoes.PUBLISH ->
                chatText(does, next, torn)?.let(hub::askChat)
            StepDoes.OPEN_PR -> next.push?.let(draft.pull::show)
            StepDoes.FINISH -> end("continue")
            StepDoes.ABORT -> end("abort")
            StepDoes.PR -> hub.go(Place(PULLS_ROUTE, next.push?.pr?.toString().orEmpty()))
            StepDoes.LIVE -> hub.go(Place(DEPLOY_ROUTE))
            StepDoes.SIGN_IN -> {
                // The form then has Open it again, also when you give up on it.
                draft.pull.refused = null
                hub.setup.signIn(GITHUB, open = link)
            }
            StepDoes.CHAT -> hub.showChat(chat)
        }
    }

    fun tickOf(path: String) = rows.indexOfFirst { it.file.path == path }.takeIf { it >= 0 }?.let(ticks::get)

    fun flip(row: ChangeRow) {
        if (!halted) {
            draft.ticks = draft.ticks.flip(row.file.path, rows)
        } else {
            val action = if (isWhole(row)) "unstage" else "stage"
            hub.git(action, pathsBody(listOf(row.file)), "Could not $action") { reload() }
        }
    }

    fun flipAll() {
        if (!halted) {
            draft.ticks = draft.ticks.flipAll(rows)
        } else {
            val action = if (headingTick(ticks) == Tick.ON) "unstage" else "stage"
            hub.git(action, pathsBody(rows.map { it.file }), "Could not $action") { reload() }
        }
    }

    // Writes the staged text of a file of which a change was put in or left out.
    fun stagePart(path: String, content: String, done: () -> Unit) {
        // From the staging before it.
        val after = draft.ticks.part(path, rows)
        hub.git("stage-hunk", stagedBody(path, content), "Not changed") { ok ->
            if (ok) draft.ticks = after
            reload()
            done()
        }
    }

    // A file that is staged whole has nothing to go back to until git lets go of it.
    fun undo(list: List<ChangeRow>, all: Boolean = false) {
        val files = list.map { it.file }
        val whole = list.filter(::isWhole).map { it.file }
        val discard = { hub.undoFiles("discard", files, all) { reload() } }
        if (whole.isEmpty()) return discard()
        hub.git("unstage", pathsBody(whole), "Not undone") { if (it) discard() else reload() }
    }
}

private val ApiError.isConflict get() = "stopped on conflicts" in message.orEmpty()

private fun pulledText(reply: PullReply, keeping: Boolean): String {
    val n = reply.pulled
    val said = when (n) {
        null -> "Pulled"
        0 -> "Already up to date"
        else -> "Pulled $n ${if (n == 1) "commit" else "commits"}"
    }
    return when {
        reply.clash != null -> "Pulled, but your changes clash with it. They are safe in Kept copies."
        keeping -> "$said. Your changes are back."
        else -> said
    }
}
