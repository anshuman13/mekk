package no.pradhan.agentview.nativeapp.chat.router

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.settings.SettingsPage
import no.pradhan.agentview.nativeapp.settings.usedMac
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RoundMore

private val FOR_NEW = UseWords("New sessions use it", "Use it for new sessions")

// Settings, OpenRouter: the key while there is none, then the models with their price and the one new sessions use. The
// key itself is changed from the menu.
@Composable
internal fun RouterPage(hub: Hub, onBack: () -> Unit) {
    val router = rememberRouter(hub, fresh = true)
    val view = router.view
    val mac = usedMac(hub)
    var replace by remember { mutableStateOf(false) }
    var remove by remember { mutableStateOf(false) }
    val menu: @Composable ColumnScope.(() -> Unit) -> Unit = { close ->
        MenuItem("Refresh", "refresh", {
            close()
            router.read(true)
        })
        MenuItem("Replace key", "key", {
            close()
            replace = true
        })
        MenuItem("Remove key", "trash", {
            close()
            remove = true
        }, danger = true)
    }
    val dots: @Composable RowScope.() -> Unit = { RoundMore(menu) }
    SettingsPage("OpenRouter", onBack, actions = dots.takeIf { view?.hasKey == true && !hub.readOnly }) {
        when {
            view == null -> NoModels(router)
            view.hasKey -> {
                PageLine("Dollars for a million tokens, in / out.")
                router.failed?.let { HintLine(it, error = true) }
                RouterModels(router, view, view.selection?.id, FOR_NEW, enabled = !hub.readOnly) {
                    router.use(it)
                    hub.notify("New sessions use ${modelName(it.id)}")
                }
            }
            hub.readOnly -> HintLine("No key is saved on the Mac")
            else -> KeyForm(router, "Save", mac, {}, Modifier.padding(horizontal = Tokens.listPad))
        }
    }
    if (replace) ReplaceKeySheet(router, mac) { replace = false }
    if (remove) {
        ConfirmDialog(
            "Remove the OpenRouter key?",
            "Sessions that run on OpenRouter stop.",
            "Remove",
            router::removeKey,
            onDismiss = { remove = false }
        )
    }
}

// The key stays in plain remember, so Android does not save it with the page, and it goes when the Mac has it.
@Composable
private fun KeyForm(
    router: RouterState,
    action: String,
    mac: String,
    onDone: () -> Unit,
    modifier: Modifier = Modifier
) {
    var key by remember { mutableStateOf("") }
    val save = {
        if (key.isNotBlank() && !router.busy) {
            router.saveKey(key) {
                key = ""
                onDone()
            }
        }
    }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Tokens.sp6)) {
        TextField(
            key,
            { key = it },
            label = "Key",
            singleLine = true,
            keyboardOptions = KeyboardOptions(
                autoCorrectEnabled = false,
                keyboardType = KeyboardType.Password,
                imeAction = ImeAction.Done
            ),
            keyboardActions = KeyboardActions(onDone = { save() })
        )
        Text("You pay OpenRouter per use. The key is kept on $mac.", style = Type.meta, color = palette.fgMuted)
        router.failed?.let { Text(it, style = Type.subheadline, color = palette.err) }
        Button(
            action,
            save,
            variant = ButtonVariant.Filled,
            enabled = key.isNotBlank() && !router.busy,
            fill = true
        )
    }
}

@Composable
private fun ReplaceKeySheet(router: RouterState, mac: String, onDismiss: () -> Unit) =
    Sheet(onDismiss, "Replace the key?", full = false) {
        KeyForm(router, "Replace", mac, onDismiss)
        Button("Cancel", onDismiss, Modifier.padding(top = Tokens.sp4), fill = true)
    }
