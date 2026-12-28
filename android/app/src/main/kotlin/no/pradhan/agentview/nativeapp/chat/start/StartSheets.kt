package no.pradhan.agentview.nativeapp.chat.start

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.chat.account.MoveSheet
import no.pradhan.agentview.nativeapp.chat.composer.PickRow
import no.pradhan.agentview.nativeapp.chat.composer.shortModel
import no.pradhan.agentview.nativeapp.chat.router.RouterPicker
import no.pradhan.agentview.nativeapp.net.AccountName
import no.pradhan.agentview.nativeapp.net.OnAccount
import no.pradhan.agentview.nativeapp.net.StartHow

@Composable
internal fun StartSheets(hub: Hub, f: Fresh, sheet: StartSheet, onDismiss: () -> Unit) {
    val info by hub.fresh.info.collectAsStateWithLifecycle()
    val how = f.picked.over(info?.how ?: StartHow())
    when (sheet) {
        StartSheet.Project -> ProjectSheet(hub, "Project", f.cwd, hub.fresh::pick, onDismiss)
        StartSheet.Model -> ModelSheet(hub, f, how, onDismiss)
        StartSheet.Place -> ChoiceSheet("Where it works", PLACES, placeOf(how), {
            hub.fresh.choose(StartHow(place = it.value))
        }, onDismiss)
        StartSheet.Way -> ChoiceSheet("How it starts", WAYS, wayOf(how), {
            hub.fresh.choose(StartHow(start = it.value))
        }, onDismiss)
        StartSheet.Account -> f.onAccount(info)?.let { on ->
            AccountSheet(on, info?.accounts.orEmpty(), hub.fresh::chooseAccount, onDismiss)
        }
        StartSheet.More -> MoreSheet(how, info?.provider != "codex", hub.fresh::choose, onDismiss)
    }
}

@Composable
private fun ModelSheet(hub: Hub, f: Fresh, how: StartHow, onDismiss: () -> Unit) {
    val at = rememberStartModel(hub, f)
    val pick = { model: String ->
        hub.fresh.choose(StartHow(model = model))
        onDismiss()
    }
    Sheet(onDismiss, "Model", padded = false) {
        if (at.group == ROUTER_GROUP) {
            RouterPicker(hub, how.model, pick)
        } else {
            at.models.forEach { m ->
                val name = shortModel(m.displayName.ifEmpty { m.value })
                ChoiceRow(name, m.description, m.value == at.on, onClick = { pick(m.value) })
            }
        }
    }
}

@Composable
private fun ChoiceSheet(
    title: String,
    choices: List<StartChoice>,
    now: StartChoice,
    onPick: (StartChoice) -> Unit,
    onDismiss: () -> Unit
) = Sheet(onDismiss, title, padded = false) {
    choices.forEach { c ->
        ChoiceRow(c.label, c.about, c == now, onClick = {
            onPick(c)
            onDismiss()
        })
    }
}

@Composable
private fun AccountSheet(
    on: OnAccount,
    accounts: List<AccountName>,
    onPick: (AccountName) -> Unit,
    onDismiss: () -> Unit
) {
    var asked by remember { mutableStateOf<AccountName?>(null) }
    asked?.let { to ->
        return MoveSheet(to, on.own.name) { yes ->
            if (yes) onPick(to)
            onDismiss()
        }
    }
    Sheet(onDismiss, "Account", padded = false) {
        accounts.forEach { a ->
            ChoiceRow(a.name, null, a.id == on.used.id, onClick = {
                // Going back to the own account never asks.
                if (a.id == on.used.id || a.id == on.own.id) {
                    onPick(a)
                    onDismiss()
                } else {
                    asked = a
                }
            })
        }
    }
}

// Of a new chat and of one that runs. Without `styles` for a provider that has none, such as Codex.
@Composable
internal fun MoreSheet(how: StartHow, styles: Boolean, onPick: (StartHow) -> Unit, onDismiss: () -> Unit) =
    Sheet(onDismiss, "How it works for you") {
        Cards("Permission", PERMISSIONS, permissionOf(how)) { onPick(permitted(it)) }
        if (styles) Cards("How it writes", STYLES, styleOf(how)) { onPick(StartHow(style = it.value)) }
        Button("Done", onDismiss, Modifier.padding(top = Tokens.sp8), ButtonVariant.Filled, fill = true)
    }

@Composable
private fun Cards(title: String, choices: List<StartChoice>, now: StartChoice?, onPick: (StartChoice) -> Unit) {
    SectionHeader(title)
    Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        choices.forEach { c -> PickRow(c.option, false, c == now) { onPick(c) } }
    }
}
