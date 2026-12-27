package no.pradhan.agentview.nativeapp.finance

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.lifecycle.viewModelScope
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonsAcross
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import io.github.anshuman13.tilework.stateLine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.WhereHeader

private const val MAX_STATEMENT_BYTES = 20_000_000L
private const val STATEMENTS = "https://www.interactivebrokers.com/sso/Login?RL=1"

// The server's words for a file whose account is not here yet.
private const val NEW_ACCOUNT = "It belongs to an account Mekk does not know"
private val CSV = arrayOf(
    "text/csv",
    "text/comma-separated-values",
    "application/csv",
    "text/plain",
    "application/pdf",
    "application/octet-stream"
)

internal fun displayName(ctx: Context, uri: Uri): String =
    ctx.contentResolver.query(uri, null, null, null, null)?.use { c ->
        val at = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
        if (c.moveToFirst() && at >= 0) c.getString(at) else null
    } ?: uri.lastPathSegment ?: "file"

// One file and what came of it: added, or why it was refused, or neither while it waits.
private data class SentFile(val name: String, val uri: Uri, val added: Added? = null, val refused: String? = null) {
    val waits get() = added == null && refused == null
}

// The files of the page, sent one after the other. They go on when the page is left.
@Stable
private class Statements(private val hub: Hub, private val ctx: Context, private val onDone: () -> Unit) {
    var files by mutableStateOf(emptyList<SentFile>())
        private set

    fun send(uris: List<Uri>) {
        if (uris.isEmpty()) return
        if (hub.readOnly) return hub.notify(READ_ONLY_SENT)
        files = uris.map { SentFile(displayName(ctx, it), it) }
        hub.viewModelScope.launch {
            files.indices.forEach { one(it, ask = true) }
            onDone()
        }
    }

    fun addAccount(at: Int) {
        files = files.mapIndexed { i, f -> if (i == at) f.copy(refused = null) else f }
        hub.viewModelScope.launch {
            one(at, ask = false)
            onDone()
        }
    }

    fun clear() {
        files = emptyList()
    }

    private suspend fun one(at: Int, ask: Boolean) {
        val file = files.getOrNull(at) ?: return
        val bytes = withContext(Dispatchers.IO) {
            runCatching { ctx.contentResolver.openInputStream(file.uri)?.use { it.readBytes() } }.getOrNull()
        }
        val done = when {
            bytes == null -> file.copy(refused = "Could not read the file")
            bytes.size > MAX_STATEMENT_BYTES -> file.copy(refused = "It is larger than 20 MB")
            else -> hub.finance.upload(file.name, bytes, ask).fold(
                { file.copy(added = it) },
                { file.copy(refused = it.message ?: "Not added") }
            )
        }
        files = files.mapIndexed { i, f -> if (i == at) done else f }
    }
}

private fun addedText(a: Added): String = if (a.skipped == 0) {
    "${plural(a.added, "transaction")} added"
} else {
    "${a.added} added, ${a.skipped} were here already"
}

// Upload a statement: how to get the file, and after it what each file added.
@Composable
internal fun StatementPage(hub: Hub, onBack: () -> Unit, onDone: () -> Unit) {
    val ctx = LocalContext.current.applicationContext
    val sent = remember { Statements(hub, ctx, onDone) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { sent.send(it) }
    val choose = { picker.launch(CSV) }
    Column(Modifier.fillMaxSize()) {
        WhereHeader(null, FinancePage.Statement.under, onBack)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            LargeTitle(FinancePage.Statement.title)
            if (sent.files.isEmpty()) Steps() else Results(sent)
        }
        if (sent.files.any { it.waits }) return@Column
        ButtonsAcross(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)) {
            when {
                sent.files.isEmpty() -> FootButton("Choose files", choose, filled = true)
                sent.files.all { it.added == null } -> FootButton("Choose other files", choose, filled = true)
                else -> {
                    FootButton("Choose more files", choose)
                    FootButton("Done", {
                        sent.clear()
                        onBack()
                    }, filled = true)
                }
            }
        }
    }
}

@Composable
private fun Steps() = Column {
    val links = LocalUriHandler.current
    ListRow("1. Open Interactive Brokers", "Statements, then Activity", dense = true, fitState = true, state = {
        Button("Open", { links.openUri(STATEMENTS) }, size = ButtonSize.Sm)
    })
    ListRow("2. Download a year as CSV", "One file for each year", dense = true)
    ListRow("3. Choose the files here", dense = true)
}

@Composable
private fun Results(sent: Statements) = Column {
    sent.files.forEachIndexed { i, f ->
        val line = when {
            f.added != null -> addedText(f.added)
            f.refused != null -> stateLine(f.refused, palette.err)
            else -> "Reading"
        }
        val add: (@Composable () -> Unit)? = if (f.refused?.startsWith(NEW_ACCOUNT) == true) {
            { Button("Add the account", { sent.addAccount(i) }, size = ButtonSize.Sm) }
        } else {
            null
        }
        ListRow(f.name, line, dense = true, fitState = true, state = add?.let { { it() } })
    }
    if (sent.files.any { it.waits }) return@Column
    val totals = sent.files.mapNotNull { it.added?.total?.ifEmpty { null } }.distinct()
    if (sent.files.all { it.added == null }) HintLine("Nothing was added")
    totals.forEach { HintLine(it) }
}
