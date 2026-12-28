package no.pradhan.agentview.nativeapp.finance.personal

import android.net.Uri
import android.util.Base64
import android.view.View
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Dialog
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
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
        PasswordDialog({ password ->
            locked = null
            send(file, password)
        }, { locked = null })
    }
    return SlipFile(busy) { picker.launch(TYPES) }
}

private const val ASKED = "Password of the PDF"

// Tilework's fields can't hide what is typed. The password is not saved with the page, and no autofill service sees it.
@Composable
private fun PasswordDialog(onRead: (String) -> Unit, onDismiss: () -> Unit) {
    val password = remember { TextFieldState() }
    val read = { onRead(password.text.toString()) }
    Dialog(ASKED, onDismiss, {
        Button("Cancel", onDismiss)
        Button("Read", read, variant = ButtonVariant.Filled, enabled = password.text.isNotEmpty())
    }) {
        val view = LocalView.current
        val focus = remember { FocusRequester() }
        val shape = RoundedCornerShape(Tokens.radius)
        SideEffect { view.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS }
        LaunchedEffect(focus) { focus.requestFocus() }
        BasicSecureTextField(
            password,
            Modifier.fillMaxWidth().focusRequester(focus).semantics { contentDescription = ASKED },
            textStyle = Type.body.copy(color = palette.fg),
            cursorBrush = SolidColor(palette.accent),
            onKeyboardAction = { if (password.text.isNotEmpty()) read() },
            decorator = { field ->
                Box(
                    Modifier.heightIn(min = Tokens.touch).background(palette.sunken, shape)
                        .border(Tokens.hairline, palette.fg, shape).padding(horizontal = Tokens.sp6),
                    contentAlignment = Alignment.CenterStart
                ) { field() }
            }
        )
    }
}
