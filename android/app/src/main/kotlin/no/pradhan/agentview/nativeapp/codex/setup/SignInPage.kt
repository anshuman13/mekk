package no.pradhan.agentview.nativeapp.codex.setup

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import io.github.anshuman13.tilework.rememberPasteText
import no.pradhan.agentview.nativeapp.settings.RowGroup
import no.pradhan.agentview.nativeapp.settings.SettingsPage
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.WhileStarted

private const val NOT_A_CODE = "That is not the code. Copy it from the sign-in page, then paste again."
private const val PRIVATE = "Wrong account in the browser? Copy the link and open it in a private window."

// A sign-in that is under way, as a page of its own with one step at a time: open its page, paste the code, done.
@Composable
internal fun SignInPage(setup: SetupState, signing: Signing, where: String = "Accounts") {
    val uri = LocalUriHandler.current
    val open = { url: String ->
        runCatching { uri.openUri(url) }
        Unit
    }
    // The code stays in plain remember: it must not be in the state Android saves.
    var code by remember(signing.id) { mutableStateOf("") }
    val again = {
        code = ""
        setup.signIn(signing.id)
    }
    WhileStarted(signing.step.follows) { setup.follow() }
    SettingsPage("Sign in to ${signInName(setup.accounts, signing)}", setup::cancel, where) {
        when (val step = signing.step) {
            Step.Starting -> Loading("Getting the sign-in page")
            Step.Checking -> Loading("Checking the code")
            Step.Installing -> Loading("Installing on the Mac. The sign-in page comes after that.")
            is Step.Done -> SignedIn(step, setup::cancel, again)
            is Step.Missing -> {
                PageLine(step.why)
                Buttons {
                    Main(step.install) { setup.signIn(signing.id, install = true) }
                    step.docs?.let { url -> Other("Read the docs") { open(url) } }
                }
            }
            is Step.Paste -> PasteCode(setup, step, code, { code = it }) { open(step.url) }
            is Step.Type -> TypeCode(setup, step, signing.notYet) { open(step.url) }
            is Step.Failed -> DidNotWork(step, code, again)
        }
    }
}

@Composable
private fun Buttons(content: @Composable () -> Unit) = Column(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad, vertical = Tokens.sp6),
    Arrangement.spacedBy(Tokens.sp4)
) { content() }

@Composable
private fun Main(label: String, onClick: () -> Unit) =
    Button(label, onClick, variant = ButtonVariant.Filled, size = ButtonSize.Lg, fill = true)

@Composable
private fun Other(label: String, onClick: () -> Unit) =
    Button(label, onClick, variant = ButtonVariant.Raised, size = ButtonSize.Lg, fill = true)

// The browser gives the account it has open. Another one than you meant is said here.
@Composable
private fun SignedIn(step: Step.Done, onDone: () -> Unit, onAgain: () -> Unit) {
    RowGroup(null, { ListRow("Signed in", step.email) })
    if (step.warns != null) PageLine(step.warns)
    Buttons {
        Main(if (step.warns == null) "Done" else "Keep it", onDone)
        Other(if (step.warns == null) "Wrong account" else "Sign in again", onAgain)
    }
}

@Composable
private fun DidNotWork(step: Step.Failed, code: String, onAgain: () -> Unit) {
    var shows by remember(step) { mutableStateOf(false) }
    if (code.isEmpty()) PageLine(step.why) else CodeField(code, {}, error = step.why)
    if (shows) step.detail?.let { SelectionContainer { PageLine(it) } }
    Buttons {
        Main(step.again, onAgain)
        if (step.detail != null && !shows) Other("Show why") { shows = true }
    }
}

@Composable
private fun CodeField(
    code: String,
    onChange: (String) -> Unit,
    error: String?,
    focus: FocusRequester? = null,
    onSend: () -> Unit = {}
) = TextField(
    code,
    onChange,
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)
        .then(focus?.let { Modifier.focusRequester(it) } ?: Modifier),
    singleLine = true,
    label = "Code",
    error = error,
    keyboardOptions = KeyboardOptions(
        capitalization = KeyboardCapitalization.None,
        autoCorrectEnabled = false,
        imeAction = ImeAction.Send
    ),
    keyboardActions = KeyboardActions(onSend = { onSend() })
)

@Composable
private fun PasteCode(
    setup: SetupState,
    step: Step.Paste,
    code: String,
    onCode: (String) -> Unit,
    onOpen: () -> Unit
) = Column {
    var opened by remember(step) { mutableStateOf(false) }
    val copy = rememberCopyText()
    val open = {
        opened = true
        onOpen()
    }
    PageLine(step.expects?.let { "Use $it. The page opens on this phone." } ?: "The page opens on this phone.")
    if (opened) {
        SendCode(setup, code, onCode, open)
    } else {
        Buttons {
            Main("Open the page", open)
            // For another browser or a private window, where the code comes from then.
            Other("Copy the link") {
                copy(step.url, "Link")
                opened = true
            }
        }
    }
}

@Composable
private fun SendCode(setup: SetupState, code: String, onCode: (String) -> Unit, onOpen: () -> Unit) = Column {
    val paste = rememberPasteText()
    val focus = remember { FocusRequester() }
    var wrong by remember { mutableStateOf(false) }
    val send = { text: String ->
        onCode(text)
        wrong = !isCode(text)
        if (!wrong) setup.sendCode(text)
    }
    WhileStarted {
        focus.requestFocus()
        setup.check(pressed = false)
    }
    val type = { text: String ->
        onCode(text)
        wrong = false
    }
    CodeField(code, type, NOT_A_CODE.takeIf { wrong }, focus) { if (code.isNotBlank()) send(code) }
    Buttons {
        if (code.isBlank()) Main("Paste code") { send(paste().orEmpty()) } else Main("Continue") { send(code) }
        Other("Open the page again", onOpen)
    }
}

@Composable
private fun TypeCode(setup: SetupState, step: Step.Type, notYet: Boolean, onOpen: () -> Unit) = Column {
    val copy = rememberCopyText()
    val copyCode = { copy(step.code, "Code") }
    WhileStarted { setup.check(pressed = false) }
    PageLine(if (notYet) "Not signed in yet." else "Type this code on the page. Mekk goes on by itself.")
    Text(
        step.code,
        Modifier.fillMaxWidth().clickable(onClickLabel = "Copy", onClick = copyCode).padding(vertical = Tokens.sp12),
        style = Type.pageTitle.copy(fontFamily = Mono.fontFamily, textAlign = TextAlign.Center),
        color = palette.fgStrong
    )
    Buttons {
        Main("Copy it and open the page") {
            copyCode()
            onOpen()
        }
        Other("Copy the link") { copy(step.url, "Link") }
        Other("Check now") { setup.check(pressed = true) }
    }
    step.note?.let { PageLine(it, Modifier.padding(bottom = Tokens.sp4)) }
    PageLine(PRIVATE)
}
