package no.pradhan.agentview.nativeapp.workspace

import androidx.compose.runtime.Composable
import io.github.anshuman13.tilework.EmptyState

private const val KB = 1_000L
private const val MB = 1_000_000L

// `lone`: no file of this kind opens on the phone.
private class Kind(val name: String, val lone: Boolean, vararg val endings: String)

private val KINDS = listOf(
    Kind("a film", true, "mp4", "mov", "mkv", "webm", "avi", "m4v"),
    Kind("a sound file", true, "mp3", "wav", "m4a", "flac", "ogg", "aac"),
    Kind("an archive", true, "zip", "gz", "tgz", "tar", "7z", "rar", "dmg", "jar"),
    Kind("a table", false, "csv", "tsv"),
    Kind("a spreadsheet", true, "xlsx", "xls", "numbers"),
    Kind("a PDF", true, "pdf"),
    Kind("a text file", false, "txt", "log", "json", "xml", "sql", "md")
)

private fun kindOf(path: String) =
    path.substringAfterLast('/').substringAfterLast('.', "").lowercase().let { e -> KINDS.find { e in it.endings } }

private fun sizeText(size: Long) = when {
    size < KB -> "$size bytes"
    size < MB -> "${(size + KB / 2) / KB} kB"
    else -> "${(size + MB / 2) / MB} MB"
}

// "photos.zip is an archive of 1 MB". The desktop's workspace/editor/cannot.rs says the same.
fun cannotShow(path: String, size: Long?): String {
    val kind = kindOf(path)?.name
    val what = kind ?: "a file Mekk does not know"
    val of = size?.let { if (kind == null) ", of ${sizeText(it)}" else " of ${sizeText(it)}" }.orEmpty()
    return "${path.substringAfterLast('/')} is $what$of"
}

fun onlyOnMac(path: String) = kindOf(path)?.lone == true

private val TOO_LARGE = Regex("^File is (\\d+) MB, too large to show$")

// The size the server names when it refuses one that is too large.
fun tooLarge(error: String?): Long? = error?.let { TOO_LARGE.find(it) }?.groupValues?.get(1)?.toLongOrNull()?.times(MB)

@Composable
internal fun CannotShow(path: String, size: Long?) = EmptyState(
    cannotShow(path, size),
    hint = "Mekk shows text, tables and pictures, text and tables up to 5 MB. Open this one on the Mac.",
    icon = "file",
    small = false
)
