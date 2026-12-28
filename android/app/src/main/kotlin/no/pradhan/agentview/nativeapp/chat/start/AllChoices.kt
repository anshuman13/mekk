package no.pradhan.agentview.nativeapp.chat.start

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.startNew
import no.pradhan.agentview.nativeapp.chat.composer.NEW_BOX
import no.pradhan.agentview.nativeapp.chat.composer.holds
import no.pradhan.agentview.nativeapp.net.StartHow
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// Every choice of a new session on one page, under its words. A choice opens in a sheet. Back leads to the box, which
// has the same words.
@Composable
internal fun AllChoices(hub: Hub, f: Fresh, onBack: () -> Unit, onSheet: (StartSheet) -> Unit) {
    val info by hub.fresh.info.collectAsStateWithLifecycle()
    val held by hub.boxFiles.held.collectAsStateWithLifecycle()
    val how = f.picked.over(info?.how ?: StartHow())
    val model = rememberStartModel(hub, f).name
    BackHandler(onBack = onBack)
    // The choices have the room of the keyboard until you type.
    val focus = LocalFocusManager.current
    LaunchedEffect(Unit) { focus.clearFocus() }
    // The pointer input keeps a tap from the page under it.
    Column(Modifier.fillMaxSize().background(palette.bg).pointerInput(Unit) {}.statusBarsPadding().imePadding()) {
        WhereHeader(null, "", onBack)
        LargeTitle("New session")
        f.failed?.let { NotStarted(it, hub::startNew) }
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(Tokens.listPad),
            verticalArrangement = Arrangement.spacedBy(Tokens.sp6)
        ) {
            ChoiceBlock(Modifier.heightIn(min = Tokens.scrollShort)) {
                InlineField(
                    f.text,
                    hub.fresh::type,
                    WORDS,
                    Modifier.fillMaxWidth().padding(Tokens.sp7),
                    placeholder = WORDS,
                    maxLines = Int.MAX_VALUE,
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences)
                )
            }
            ChoiceBlock {
                SettingsRow("Project", value = f.cwd?.let(::folderName) ?: "Folder", onClick = {
                    onSheet(StartSheet.Project)
                })
                // Some folders have no copies, such as one outside git.
                if (info?.copies == true) {
                    SettingsRow("Works in", value = placeOf(how).label, onClick = { onSheet(StartSheet.Place) })
                }
                SettingsRow("Starts", value = wayOf(how).label, onClick = { onSheet(StartSheet.Way) })
                SettingsRow("Model", value = model, onClick = { onSheet(StartSheet.Model) })
                val on = f.onAccount(info)
                if (on != null && info?.accounts.orEmpty().size > 1) {
                    SettingsRow("Account", value = on.used.name, onClick = { onSheet(StartSheet.Account) })
                }
            }
            ChoiceBlock {
                val more = listOfNotNull(permissionOf(how)?.label, styleOf(how)?.label?.lowercase())
                SettingsRow("More", value = more.joinToString(), onClick = { onSheet(StartSheet.More) })
            }
        }
        val ready = f.text.isNotBlank() && !holds(hub.boxFiles.rows(NEW_BOX, f.marks, held))
        FootButtons(hub.shell.snackFloor) { FootButton("Start", hub::startNew, filled = true, enabled = ready) }
    }
}

@Composable
private fun ChoiceBlock(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) = Column(
    modifier.fillMaxWidth().clip(RoundedCornerShape(Tokens.radiusSheet)).background(palette.groupCard),
    content = content
)
