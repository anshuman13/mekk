package no.pradhan.agentview.nativeapp.codex.overview

import android.webkit.MimeTypeMap
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.chat.composer.attachMark
import no.pradhan.agentview.nativeapp.codex.SendTo
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.sendFailure
import java.io.File
import java.util.UUID

// A file in the box stays on the phone until Send, and the text names it as [Image: photo-1a2b3c4d.jpg] or
// [File: file-1a2b3c4d-menu.pdf]. It goes first, then the words with its name on the Mac, so one that did not arrive
// leaves both in the box.

private const val JPEG = "image/jpeg"
private const val ID_CHARS = 8
private const val DAY_MS = 86_400_000L
private const val NAME_CHARS = 60
private val KEPT =
    Regex("""\[(?:Image|File): ((?:photo-[0-9a-f]{$ID_CHARS}\.jpg)|(?:file-[0-9a-f]{$ID_CHARS}-[\w.-]+))]""")
private val ODD = Regex("""[^\w.-]+""")

// failed is why `text` did not go.
data class AskSend(val busy: Boolean = false, val text: String = "", val failed: String? = null)

private class FileGone : Exception("The file is no longer on the phone. Add it again.")

private class NotAPhoto : Exception("An answer to Mordin takes only photos.")

private val Hub.askFolder get() = File(app.noBackupFilesDir, "asked")

fun hasFile(text: String) = KEPT.containsMatchIn(text)

private fun namesIn(text: String) = KEPT.findAll(text).map { it.groupValues[1] }.toSet()

// By its ending, as the name is all that is kept of a file.
private fun mimeOf(name: String) =
    MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
        ?: "application/octet-stream"

// The file's mark, null when it could not be kept.
suspend fun Hub.keepAskFile(name: String, mime: String, bytes: ByteArray): String? = attempt {
    withContext(Dispatchers.IO) {
        clearOld()
        val id = UUID.randomUUID().toString().take(ID_CHARS)
        val kept = if (mime == JPEG) "photo-$id.jpg" else "file-$id-${name.replace(ODD, "-").takeLast(NAME_CHARS)}"
        askFolder.mkdirs()
        File(askFolder, kept).writeBytes(bytes)
        attachMark(mimeOf(kept), kept)
    }
}.onFailure { notify("The file could not be kept: ${it.message}") }.getOrNull()

// Files whose text was deleted.
private fun Hub.clearOld() {
    val used = namesIn(codexDraft.value)
    val before = System.currentTimeMillis() - DAY_MS
    askFolder.listFiles().orEmpty().filter { it.name !in used && it.lastModified() < before }.forEach { it.delete() }
}

private suspend fun Hub.uploaded(text: String, to: SendTo): String {
    var out = text
    for (name in namesIn(text)) {
        val file = File(askFolder, name)
        if (!file.canRead()) throw FileGone()
        val mime = mimeOf(name)
        if (to == SendTo.Answer && !mime.startsWith("image/")) throw NotAPhoto()
        val there = if (to == SendTo.Answer) api.jobPhoto(file, mime) else api.paste(name, mime, file)
        out = out.replace(attachMark(mime, name), attachMark(mime, there))
    }
    return out
}

// go sends the words, and says why when it could not.
fun Hub.sendWithFiles(text: String, to: SendTo, go: suspend (String) -> String?) {
    if (askSend.value.busy) return
    if (readOnly) {
        notify(READ_ONLY_SENT)
        return
    }
    askSend.value = AskSend(busy = true)
    viewModelScope.launch {
        val failed = attempt { go(uploaded(text, to)) }.getOrElse { sendFailure(it as? Exception ?: throw it).text }
        askSend.value = AskSend(text = text, failed = failed)
        if (failed == null) forgetSent(text)
    }
}

// What was typed meanwhile stays.
private suspend fun Hub.forgetSent(text: String) {
    val names = namesIn(text)
    val left = codexDraft.value.removePrefix(text)
    setCodexDraft(names.fold(left) { t, n -> t.replace(attachMark(mimeOf(n), n), "") }.trimStart())
    withContext(Dispatchers.IO) { names.forEach { File(askFolder, it).delete() } }
}
