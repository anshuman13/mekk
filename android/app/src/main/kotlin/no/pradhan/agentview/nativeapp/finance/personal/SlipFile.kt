package no.pradhan.agentview.nativeapp.finance.personal

import android.net.Uri
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import io.github.anshuman13.tilework.TextDialog
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.finance.displayName
import no.pradhan.agentview.nativeapp.finance.finance

private val TYPES = arrayOf("application/pdf", "text/plain")

internal class SlipFile(val busy: Boolean, val choose: () -> Unit)

private const val PDF = "%PDF"

private class Picked(val name: String, val bytes: ByteArray) {
    val isPdf get() = bytes.decodeToString(0, minOf(bytes.size, PDF.length)) == PDF
}

// Reads a payslip from a text file at once, and from a PDF with its password, which is not kept.
@Composable
internal fun rememberSlipFile(hub: Hub, onSave: () -> Unit): SlipFile {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var locked by remember { mutableStateOf<Picked?>(null) }
    val send = { file: Picked, password: String ->
        busy = true
        scope.launch {
            val data = Base64.encodeToString(file.bytes, Base64.NO_WRAP)
            hub.finance.payslip(file.name, data, password).fold({ n ->
                hub.notify(if (n == 0) "This payslip was here already" else "Payslip added")
                onSave()
            }, { hub.notify("Not read: ${it.message}") })
            busy = false
        }
        Unit
    }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            val bytes = withContext(Dispatchers.IO) {
                runCatching { ctx.contentResolver.openInputStream(uri)?.use { it.readBytes() } }.getOrNull()
            }
            val file = bytes?.let { Picked(displayName(ctx, uri), it) }
            when {
                file == null -> hub.notify("Could not read the file")
                file.isPdf -> locked = file
                else -> send(file, "")
            }
        }
    }
    locked?.let { file ->
        TextDialog("Password of the PDF", "", "Read", { password ->
            locked = null
            send(file, password)
        }, { locked = null })
    }
    return SlipFile(busy) { picker.launch(TYPES) }
}
