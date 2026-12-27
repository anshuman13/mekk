package no.pradhan.agentview.nativeapp.chat.account

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.DeepLink
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.hideAccount
import no.pradhan.agentview.nativeapp.app.hub.setAccount
import no.pradhan.agentview.nativeapp.net.AccountName
import no.pradhan.agentview.nativeapp.net.OnAccount
import no.pradhan.agentview.nativeapp.net.SessionInfo
import no.pradhan.agentview.nativeapp.ui.select

// Over the box of a chat: what it waits for, or that it uses the other account.
@Composable
internal fun ChatAccountLine(hub: Hub, chat: String, session: SessionInfo?) {
    val on = session?.takeIf { it.archived == null }?.onAccount ?: return
    val begins by hub.store.state.select(chat) { s ->
        s.shownId == chat && s.before == 0 && s.events.all { it.kind == "user" && it.queued }
    }
    val connected by hub.connected.collectAsStateWithLifecycle()
    // The account changes between turns only.
    AccountBanner(hub, chat, on, begins, enabled = connected && !session.running, onHide = hub::hideAccount) {
        hub.setAccount(it.id)
    }
}

// key: what the question is about, which closes when that changes.
@Composable
internal fun AccountBanner(
    hub: Hub,
    key: String?,
    on: OnAccount,
    begins: Boolean,
    enabled: Boolean,
    // Null on the page of a new chat, which has no chat to keep it for.
    onHide: (() -> Unit)? = null,
    onMove: (AccountName) -> Unit
) {
    val line = accountLine(on, begins, System.currentTimeMillis()) ?: return
    var asked by remember(key) { mutableStateOf<AccountName?>(null) }
    val signIn = rememberSignIn(hub)
    val does = line.does?.takeIf { enabled && !hub.readOnly }
    Banner(
        line.text,
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        status = if (line.warns) Status.Warn else Status.Neutral,
        action = does?.label,
        onAction = {
            when (does) {
                is Does.Ask -> asked = does.to
                is Does.Back, is Does.Retry -> onMove(does.to)
                is Does.SignIn -> signIn(does.to.id)
                null -> Unit
            }
        },
        // What it waits for, or why it did not move, stays.
        onDismiss = onHide?.takeIf { !line.warns && !hub.readOnly }
    )
    asked?.let { to ->
        MoveSheet(to, on.own.name) { yes ->
            asked = null
            if (yes) onMove(to)
        }
    }
}

// Before everything in the chat goes to another account.
@Composable
internal fun MoveSheet(to: AccountName, own: String, onAnswer: (Boolean) -> Unit) {
    val (title, text) = moveQuestion(to, own)
    Sheet({ onAnswer(false) }, title, full = false) {
        Text(text, Modifier.padding(bottom = Tokens.sp8), style = Type.body, color = palette.fgMuted)
        Button("Cancel", { onAnswer(false) }, variant = ButtonVariant.Filled, fill = true)
        Button(title.removeSuffix("?"), { onAnswer(true) }, Modifier.padding(top = Tokens.sp4), fill = true)
    }
}

// Settings shows a sign-in that is under way.
@Composable
private fun rememberSignIn(hub: Hub): (String) -> Unit {
    val uri = LocalUriHandler.current
    return { account ->
        hub.setup.signIn("claude:$account") { runCatching { uri.openUri(it) } }
        hub.link.value = DeepLink(page = "settings", slug = "models")
    }
}
