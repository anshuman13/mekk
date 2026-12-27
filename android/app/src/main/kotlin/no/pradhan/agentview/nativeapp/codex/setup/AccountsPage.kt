package no.pradhan.agentview.nativeapp.codex.setup

import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ButtonsAcross
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.usage
import no.pradhan.agentview.nativeapp.ops.LimitLine
import no.pradhan.agentview.nativeapp.ops.UsageAccount
import no.pradhan.agentview.nativeapp.ops.limitRows
import no.pradhan.agentview.nativeapp.settings.RowGroup
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.rememberLoad

private const val OPENROUTER = "openrouter"

// Settings, Accounts: who the connected Mac is signed in as and which account has room. A signed out one stands first
// with how much waits for it; what is left of a signed in one is behind a tap.
@Composable
internal fun Accounts(hub: Hub, onRouter: () -> Unit) {
    val setup = hub.setup
    val connected by hub.connected.collectAsStateWithLifecycle()
    val (usage) = rememberLoad(connected) { hub.usage(1).accounts }
    var opened by remember { mutableStateOf<String?>(null) }
    WhileStarted(connected) { if (connected) setup.readAccounts() }
    val got = setup.accounts
    val all = got?.let { it.accounts + listOfNotNull(it.codex) }.orEmpty()
    val (out, rest) = all.partition { it.state == "lost" }
    // Only the first one that needs you has the filled button.
    val main = out.firstOrNull() ?: all.firstOrNull().takeIf { all.none { it.state == "in" } }
    if (setup.accountsFailed != null && got == null) {
        NotLoaded(
            "Could not read the accounts",
            small = true,
            raw = setup.accountsFailed,
            onRetry = setup::readAccounts
        )
    } else if (got == null) {
        Loading("Reading the accounts")
    }
    val rows = (out + rest).map { a ->
        @Composable {
            AccountRow(
                a,
                accountLine(a, all),
                a == main,
                onSignIn = { setup.signIn(a.id) }.takeIf { a.state != "in" && !hub.readOnly },
                onOpen = { opened = a.id }.takeIf { a.state == "in" || a.waiting.isNotEmpty() }
            )
        }
    }
    if (rows.isNotEmpty()) RowGroup(null, rows)
    OpenRouterRow(hub, onRouter)
    val shown = all.firstOrNull { it.id == opened } ?: return
    if (shown.state != "in") {
        WaitsSheet(shown) { opened = null }
        return
    }
    AccountSheet(
        shown,
        usageOf(usage.data, shown.id),
        setup.stayed?.takeIf { it.first == shown.id }?.second,
        onSignIn = { setup.signIn(shown.id) }.takeIf { !hub.readOnly },
        onSignOut = { setup.signOut(shown.id) }.takeIf { !hub.readOnly }
    ) { opened = null }
}

@Composable
private fun OpenRouterRow(hub: Hub, onRouter: () -> Unit) {
    val providers by hub.providers.collectAsStateWithLifecycle()
    val ready = providers.any { it.id == OPENROUTER && it.enabled }
    val value = if (ready) "You pay per use" else "Needs a key"
    RowGroup(null, { SettingsRow("OpenRouter", value = value, onClick = onRouter) })
}

@Composable
private fun WaitsSheet(a: ClaudeAccount, onDismiss: () -> Unit) =
    Sheet(onDismiss, "Waits for ${a.slot}", padded = false, full = false) {
        a.waiting.forEach { ListRow(it.title, "Routine".takeIf { _ -> it.routine }, dense = true) }
    }

@Composable
private fun AccountRow(
    a: ClaudeAccount,
    line: String,
    main: Boolean,
    onSignIn: (() -> Unit)?,
    onOpen: (() -> Unit)?
) {
    val room = roomText(a, System.currentTimeMillis())
    val look = if (main) ButtonVariant.Filled else ButtonVariant.Outlined
    val button: @Composable RowScope.() -> Unit = {
        onSignIn?.let { Button(if (a.install) "Install" else "Sign in", it, variant = look, size = ButtonSize.Sm) }
    }
    val left: @Composable RowScope.() -> Unit = { Text(room, style = Type.body, color = palette.fgMuted) }
    ListRow(
        a.slot,
        line,
        trailing = if (onSignIn != null) button else left.takeIf { room.isNotEmpty() },
        onClick = onOpen
    )
}

// One signed-in account: who, how much of its limits is left, and the ways to another one and out.
@Composable
private fun AccountSheet(
    account: ClaudeAccount,
    usage: UsageAccount?,
    stayed: String?,
    onSignIn: (() -> Unit)?,
    onSignOut: (() -> Unit)?,
    onDismiss: () -> Unit
) = Sheet(onDismiss, account.slot, padded = false, full = false) {
    var asks by remember { mutableStateOf(false) }
    PageLine(listOfNotNull(account.email, account.org).joinToString(" · "))
    val latest = usage?.latest?.copy(models = emptyList(), extra = null)
    limitRows(latest, System.currentTimeMillis()).forEach { LimitLine(it) }
    account.same?.let { SheetFault(it) }
    stayed?.let { SheetFault("Not signed out: $it") }
    ButtonsAcross(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp6)) {
        if (onSignIn != null) {
            Button("Switch account", {
                onDismiss()
                onSignIn()
            }, variant = ButtonVariant.Raised, size = ButtonSize.Lg)
        }
        if (onSignOut != null) {
            Button("Sign out", { asks = true }, variant = ButtonVariant.Raised, size = ButtonSize.Lg)
        }
    }
    if (asks && onSignOut != null) {
        ConfirmDialog(
            "Sign out of ${account.slot}?",
            "Its sessions wait until you sign in again.",
            "Sign out",
            onSignOut,
            onDismiss = { asks = false }
        )
    }
}

@Composable
private fun SheetFault(text: String) = Text(
    text,
    Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp2),
    style = Type.meta,
    color = palette.err
)
