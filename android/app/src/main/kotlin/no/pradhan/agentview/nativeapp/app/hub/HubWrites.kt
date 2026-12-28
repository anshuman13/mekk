package no.pradhan.agentview.nativeapp.app.hub

import android.net.Uri
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.share.FileState
import no.pradhan.agentview.nativeapp.app.share.keepFile
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.chat.composer.Attached
import no.pradhan.agentview.nativeapp.chat.composer.attachMark
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetings.SUMMARY_TEMPLATES
import no.pradhan.agentview.nativeapp.codex.meetings.after.Look
import no.pradhan.agentview.nativeapp.codex.meetings.after.SummaryReads
import no.pradhan.agentview.nativeapp.net.Api
import no.pradhan.agentview.nativeapp.net.ApiError
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.enc
import no.pradhan.agentview.nativeapp.ui.loadErrorText
import java.io.File
import java.util.UUID

// Sends a picked file through a copy, so a large one does not fill the memory.
internal suspend fun Hub.attachUri(uri: Uri, name: String): Attached {
    if (readOnly) return Attached(null)
    val copy = File(File(app.cacheDir, "attach"), UUID.randomUUID().toString())
    val got = withContext(Dispatchers.IO) { keepFile(app, uri, copy) }
    val large = got.state == FileState.TooLarge
    if (!large) got.problem?.let { notify("$name: $it") }
    return Attached(if (got.state == FileState.Ready) attachCopy(name, got.mime, copy) else null, large)
}

private suspend fun Hub.attachCopy(name: String, mime: String, copy: File) =
    attempt { attachMark(mime, api.paste(name, mime, copy)) }
        .also { copy.delete() }
        .onFailure { notify("Could not attach $name: ${it.message}") }
        .getOrNull()

suspend fun Hub.read(path: String): String = api.get(path, pageChat)

// Saves a file of the page chat's folder (or a Markdown file in a work folder); null when saved, else why not.
suspend fun Hub.saveFile(path: String, text: String): String? {
    if (readOnly) return READ_ONLY_SENT
    return attempt {
        api.put("/api/file?path=${enc(path)}", text, pageChat)
        null
    }.getOrElse { it.message ?: "Not saved" }
}

fun Hub.write(
    path: String,
    body: String,
    failure: String,
    done: (Boolean) -> Unit = {
    }
) = write(path, body, failure, {}) { done(it != null) }

fun Hub.runReview(action: String, run: String, failure: String, body: String = "{}", done: (Boolean) -> Unit = {}) =
    writes.run(failure, {
        try { api.post("/api/runs/$action?run=${enc(run)}", body, pageChat) } catch (
            e: ApiError
        ) { throw ApiError("$failure: ${loadErrorText(e.message.orEmpty())}", e.code) }
    }, done)

fun Hub.saveFile(
    path: String,
    content: String,
    failure: String = "Could not save ${path.substringAfterLast(
        '/'
    )}",
    done: (Boolean) -> Unit
) = writes.run(failure, {
    api.put("/api/file?path=${enc(path)}", content, pageChat)
}, done)

// Change a file in the chat's .mekk/sketches;
// the notice carries the server's reason.
private fun Hub.sketchWrite(failure: String, done: (Boolean) -> Unit, call: suspend () -> String) =
    writes.run(failure, {
        try { call() } catch (e: ApiError) {
            throw ApiError(
                "$failure: ${loadErrorText(e.message.orEmpty())}",
                e.code
            )
        } catch (e: java.io.IOException) { throw ApiError("$failure: ${loadErrorText(e.message.orEmpty())}") }
    }, done)
fun Hub.renameSketch(
    name: String,
    to: String,
    done: (Boolean) -> Unit
) = sketchWrite("Not renamed", done) { api.post("/api/sketches/rename?name=${enc(name)}&to=${enc(to)}", "", pageChat) }
fun Hub.restoreSketch(
    name: String,
    done: (Boolean) -> Unit
) = sketchWrite("Not brought back", done) { api.post("/api/sketches/restore?name=${enc(name)}", "", pageChat) }
fun Hub.closeTerminal(id: String, done: (Boolean) -> Unit) =
    writes.run("The terminal did not close", { api.delete("/api/terms?id=${enc(id)}", pageChat) }, done)
fun Hub.deleteSketch(
    name: String,
    done: (Boolean) -> Unit
) = sketchWrite("Not deleted", done) { api.delete("/api/sketches?name=${enc(name)}", pageChat) }

// A guarded write whose response is parsed and handed to `done`, or null when it did not go through.
fun <T> Hub.write(path: String, body: String, failure: String, parse: (String) -> T, done: (T?) -> Unit) {
    var out: T? = null
    writes.run(failure, { out = parse(api.post(path, body, pageChat)) }) { done(if (it) out else null) }
}

// What the pages of the meetings that are over ask the hub for.
internal class HubSummaries(private val api: Api) : SummaryReads {
    override suspend fun read(m: Row, look: Look, format: String?): Int {
        val instructions = format?.let { SUMMARY_TEMPLATES.getValue(it).instructions }
        return api.readTranscript(m.profile, m.id, instructions, format, notes = look == Look.Notes)
    }

    override suspend fun stop(m: Row) = api.stopReading(m.profile, m.id)
}

internal fun Hub.write(failure: String, block: suspend () -> Unit) {
    if (readOnly) return
    viewModelScope.launch {
        attempt { block() }.onFailure { notify(it.message?.let(::loadErrorText) ?: failure) }
    }
}

suspend fun Hub.attach(name: String, mime: String, bytes: ByteArray): String? {
    if (readOnly) return null
    return attempt {
        api.paste(name, mime, bytes)
    }.onFailure { notify("Could not attach $name: ${it.message}") }.getOrNull()
}

suspend fun Hub.image(chat: String, path: String): ByteArray? = attempt { api.image(chat, path) }.getOrNull()
