package no.pradhan.agentview.nativeapp.codex.setup

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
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
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.CloseHeader
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import io.github.anshuman13.tilework.rememberPasteText
import no.pradhan.agentview.nativeapp.ui.WhileStarted

private const val NOT_A_CODE = "That is not the code. Copy it from the sign-in page, then paste again."

// A sign-in that is under way, as a page of its own with one step at a time. Its page opens in the browser by itself.
@Composable
fun SignInPage(setup: SetupState, signing: Signing, modifier: Modifier = Modifier) {
    val uri = LocalUriHandler.current
    val open = { url: String ->
        runCatching { uri.openUri(url) }
        Unit
    }
    WhileStarted(signing.step.follows) { setup.follow(open) }
    Column(modifier.fillMaxSize().background(palette.bg)) {
        CloseHeader(
            "Sign in to ${signInName(setup.accounts, signing)}",
            setup::cancel,
            title = true
        )
        when (val step = signing.step) {
            Step.Starting -> Loading("Getting the sign-in page")
            Step.Checking -> Loading("Checking the code")
            Step.Installing -> Loading("Installing on the Mac. The sign-in page opens after that.")
            is Step.Done -> if (step.email == null) {
                Loading("Signed in")
            } else {
                StepBody { SignedInAs(step, setup::cancel) { setup.signIn(signing.id, open = open) } }
            }
            is Step.Missing -> StepBody {
                Say(step.why)
                Button(
                    step.install,
                    { setup.signIn(signing.id, install = true, open = open) },
                    variant = ButtonVariant.Filled,
                    fill = true
                )
                step.docs?.let { url -> Button("Read the docs", { open(url) }, fill = true) }
            }
            is Step.Paste -> StepBody { PasteCode(setup, step) { open(step.url) } }
            is Step.Type -> StepBody { TypeCode(setup, step, signing.notYet) { open(step.url) } }
            is Step.Failed -> StepBody { DidNotWork(step) { setup.signIn(signing.id, open = open) } }
        }
    }
}

@Composable
private fun StepBody(content: @Composable ColumnScope.() -> Unit) = Column(
    Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Tokens.listPad),
    verticalArrangement = Arrangement.spacedBy(Tokens.sp6),
    content = content
)

// The browser gives the account it has open, so the address is said, and what is wrong with it.
@Composable
private fun ColumnScope.SignedInAs(step: Step.Done, onDone: () -> Unit, onAgain: () -> Unit) {
    Say("Signed in as ${step.email}")
    val warns = step.warns
    if (warns == null) {
        Button("Done", onDone, variant = ButtonVariant.Filled, fill = true)
        Button("Wrong account", onAgain, fill = true)
    } else {
        Text(warns, style = Type.subheadline, color = palette.warn)
        Button("Sign in again", onAgain, variant = ButtonVariant.Filled, fill = true)
        Button("Keep it", onDone, fill = true)
    }
}

@Composable
private fun ColumnScope.DidNotWork(step: Step.Failed, onAgain: () -> Unit) {
    var shows by remember(step) { mutableStateOf(false) }
    Say(step.why)
    if (shows) step.detail?.let { SelectionContainer { Muted(it) } }
    Button(step.again, onAgain, variant = ButtonVariant.Filled, fill = true)
    if (step.detail != null && !shows) Button("Show why", { shows = true }, fill = true)
}

// The code stays in plain remember: it must not be in the state Android saves.
@Composable
private fun ColumnScope.PasteCode(setup: SetupState, step: Step.Paste, onOpen: () -> Unit) {
    val paste = rememberPasteText()
    val focus = remember { FocusRequester() }
    var code by remember { mutableStateOf("") }
    var wrong by remember { mutableStateOf(false) }
    val send = { text: String ->
        wrong = !isCode(text)
        if (!wrong) setup.sendCode(text)
    }
    WhileStarted {
        focus.requestFocus()
        setup.check(pressed = false)
    }
    Say(
        "The sign-in page is open in your browser. " +
            step.expects?.let { "Use $it. " }.orEmpty() +
            "Copy the code it shows, then come back."
    )
    TextField(
        code,
        {
            code = it
            wrong = false
        },
        Modifier.focusRequester(focus),
        placeholder = "Code",
        singleLine = true,
        keyboardOptions = KeyboardOptions(
            capitalization = KeyboardCapitalization.None,
            autoCorrectEnabled = false,
            imeAction = ImeAction.Send
        ),
        keyboardActions = KeyboardActions(onSend = { if (code.isNotBlank()) send(code) })
    )
    if (wrong) Text(NOT_A_CODE, style = Type.subheadline, color = palette.err)
    if (code.isBlank()) {
        Button("Paste code", { send(paste().orEmpty()) }, variant = ButtonVariant.Filled, fill = true)
    } else {
        Button("Send code", { send(code) }, variant = ButtonVariant.Filled, fill = true)
    }
    Muted("Wrong account in the browser? Copy the link and open it in a private window.")
    LinkButtons(step.url, onOpen)
}

@Composable
private fun ColumnScope.TypeCode(setup: SetupState, step: Step.Type, notYet: Boolean, onOpen: () -> Unit) {
    val copy = rememberCopyText()
    WhileStarted { setup.check(pressed = false) }
    Say(
        if (notYet) {
            "Not signed in yet. Type this code on the page, then check again."
        } else {
            "The sign-in page is open in your browser. Type this code there. Mekk goes on by itself."
        }
    )
    SelectionContainer { Text(step.code, style = Type.headline.copy(fontFamily = Mono.fontFamily), color = palette.fg) }
    Button("Copy code", { copy(step.code, "Code") }, variant = ButtonVariant.Filled, fill = true)
    Button("Check now", { setup.check(pressed = true) }, fill = true)
    step.note?.let { Muted(it) }
    Muted("Wrong account in the browser? Copy the link and open it in a private window.")
    LinkButtons(step.url, onOpen)
}

@Composable
private fun LinkButtons(url: String, onOpen: () -> Unit) {
    val copy = rememberCopyText()
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        Button("Copy link", { copy(url, "Link") })
        Button("Open again", onOpen)
    }
}

@Composable
private fun Say(text: String) = Text(text, style = Type.body, color = palette.fg)

@Composable
private fun Muted(text: String) = Text(text, style = Type.subheadline, color = palette.fgMuted)
