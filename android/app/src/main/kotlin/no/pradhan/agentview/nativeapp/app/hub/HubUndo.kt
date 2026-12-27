package no.pradhan.agentview.nativeapp.app.hub

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.menu.CHANGES_ROUTE
import no.pradhan.agentview.nativeapp.net.ApiError
import no.pradhan.agentview.nativeapp.net.enc
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.workspace.CopyPage
import no.pradhan.agentview.nativeapp.workspace.CopyText
import no.pradhan.agentview.nativeapp.workspace.GitFile
import no.pradhan.agentview.nativeapp.workspace.KeptCopies
import no.pradhan.agentview.nativeapp.workspace.KeptCopy
import no.pradhan.agentview.nativeapp.workspace.UndoReply
import no.pradhan.agentview.nativeapp.workspace.Undone
import no.pradhan.agentview.nativeapp.workspace.changedAsk
import no.pradhan.agentview.nativeapp.workspace.pathsBody
import no.pradhan.agentview.nativeapp.workspace.undoneLine

private const val NOTHING = "Nothing was undone"
private const val OFFER_MS = 10_000L
private const val CHANGED = 409

// A question about an undo, asked on whatever page is open.
class UndoAsk(val title: String, val detail: String, val action: String, val run: () -> Unit)

// `discard` goes back to what is staged, `revert` to the last commit.
fun Hub.undoFiles(route: String, files: List<GitFile>, all: Boolean = false, done: (Boolean) -> Unit) {
    val chat = pageChat
    undoing(chat, done) { api.post("/api/git/$route", pathsBody(files, all), chat) }
}

// Saves the file without one of its changes. `mtime` is when it was read: the server refuses when it changed since, so
// an undo never takes out newer text.
fun Hub.undoChange(path: String, text: String, mtime: Double?, done: (Boolean) -> Unit) {
    val chat = pageChat
    val read = mtime?.let { "&mtime=$it" }.orEmpty()
    undoing(chat, done) {
        try {
            api.put("/api/file?path=${enc(path)}&undo=1$read", text, chat)
        } catch (e: ApiError) {
            throw if (e.code == CHANGED) ApiError("Not undone. ${changedAsk(listOf(path)).first}", CHANGED) else e
        }
    }
}

// The server keeps a copy before it undoes anything. When it can't, nothing is undone and this can be tried again.
private fun Hub.undoing(chat: String, done: (Boolean) -> Unit, send: suspend () -> String) {
    var reply = UndoReply()
    var why: String? = null
    writes.run("Not undone", {
        try {
            reply = protocolJson.decodeFromString(send())
        } catch (e: ApiError) {
            why = e.message?.takeIf { it.startsWith(NOTHING) } ?: throw e
        }
    }) { ok ->
        why?.let {
            val detail = "${it.removePrefix("$NOTHING. ")}. Your changes are still there."
            undoAsk.value = UndoAsk(NOTHING, detail, "Retry") { undoing(chat, done, send) }
        }
        reply.undone?.let { offer(it, chat, back = false) }
        done(ok && why == null)
    }
}

private fun Hub.offer(copy: Undone, chat: String, back: Boolean) {
    val (text, action) = undoneLine(copy.files, back)
    undoable.tryEmit(Undoable(text, OFFER_MS, { bringBack(copy, chat, back) }, action))
}

// Takes back what an undo or a Bring back did. `said` gets the copy of what was there before and whether files are back
// now, or no copy when nothing was written. Without it a note says so.
fun Hub.bringBack(
    copy: Undone,
    chat: String,
    back: Boolean,
    force: Boolean = false,
    said: (Undone?, Boolean) -> Unit = { made, isBack -> made?.let { offer(it, chat, isBack) } }
) {
    var reply = UndoReply()
    writes.run("Not brought back", {
        val body = buildJsonObject {
            put("id", copy.id)
            put("force", force)
        }
        reply = protocolJson.decodeFromString(api.post("/api/git/bring-back", body.toString(), chat))
    }) {
        if (reply.changed.isNotEmpty()) {
            val (title, detail) = changedAsk(reply.changed)
            undoAsk.value = UndoAsk(title, detail, "Replace") { bringBack(copy, chat, back, force = true, said) }
        }
        said(reply.undone, !back)
        if (reply.undone != null) tellChanged(copy.files)
    }
}

private fun Hub.tellChanged(files: List<String>) {
    viewModelScope.launch { files.forEach { fileChanged.emit(it) } }
}

// The copies of the project the chat works in.
suspend fun Hub.keptCopies(chat: String): List<KeptCopy> =
    protocolJson.decodeFromString<KeptCopies>(api.get("/api/git/copies", chat)).copies

suspend fun Hub.keptCopy(chat: String, id: String): CopyPage =
    protocolJson.decodeFromString(api.get("/api/git/copy?id=${enc(id)}", chat))

suspend fun Hub.keptText(chat: String, id: String, path: String): CopyText =
    protocolJson.decodeFromString(api.get("/api/git/copy-file?id=${enc(id)}&path=${enc(path)}", chat))

// Brings these files of a kept copy back. `over` are those with other text since that are to be replaced. `done` gets
// the answer, or why nothing came back.
fun Hub.copyBack(
    chat: String,
    id: String,
    paths: List<String>,
    over: List<String>,
    done: (UndoReply, String?) -> Unit
) {
    var reply = UndoReply()
    var why: String? = null
    writes.run("Not brought back", {
        val body = buildJsonObject {
            put("id", id)
            put("paths", JsonArray(paths.map(::JsonPrimitive)))
            put("over", JsonArray(over.map(::JsonPrimitive)))
        }
        try {
            reply = protocolJson.decodeFromString(api.post("/api/git/copy-back", body.toString(), chat))
        } catch (e: ApiError) {
            val said = e.message.orEmpty()
            why = if (said.startsWith("Nothing was")) said else "Nothing was brought back. $said"
        }
    }) {
        done(reply, why)
        reply.undone?.let { tellChanged(it.files) }
    }
}

// `done` gets whether it is gone, and why not.
fun Hub.removeCopy(chat: String, id: String, done: (Boolean, String?) -> Unit) {
    var why: String? = null
    writes.run("Not removed", {
        try {
            api.post("/api/git/copy-remove", buildJsonObject { put("id", id) }.toString(), chat)
        } catch (e: ApiError) {
            why = "Not removed: ${e.message}"
        }
    }) { ok -> done(ok && why == null, why) }
}

// Says that changes did not fit after a pull. `kept` is the entry of git's stash that has them.
fun Hub.tellKept(chat: String, text: String, kept: String?) {
    val open = {
        if (pageChat != chat) open(chat)
        wantsCopy.value = kept?.let { "stash:$it" }.orEmpty()
        go(Place(CHANGES_ROUTE))
    }
    undoable.tryEmit(Undoable(text, OFFER_MS, open, "Open"))
}
