package no.pradhan.agentview.nativeapp.codex.setup

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.usage
import no.pradhan.agentview.nativeapp.ops.UsageAccount
import no.pradhan.agentview.nativeapp.ops.limitRows
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.rememberLoad

private const val OPENROUTER = "openrouter"
private const val FULL = 100

// Settings, Accounts: who the connected Mac is signed in as and which account has room. A signed out one stands first
// with what waits for it; the rest of a signed in one is behind a tap.
@Composable
fun AccountsPage(hub: Hub, onRouter: () -> Unit, modifier: Modifier = Modifier) {
    val setup = hub.setup
    val connected by hub.connected.collectAsStateWithLifecycle()
    val (usage) = rememberLoad(connected) { hub.usage(1).accounts }
    val uri = LocalUriHandler.current
    var opened by remember { mutableStateOf<String?>(null) }
    val signIn = { id: String -> setup.signIn(id) { runCatching { uri.openUri(it) } } }
    WhileStarted(connected) { if (connected) setup.readAccounts() }
    val got = setup.accounts
    val all = got?.let { it.accounts + listOfNotNull(it.codex) }.orEmpty()
    val (out, rest) = all.partition { it.state == "lost" }
    Column(modifier) {
        out.forEach { SignedOut(it, onSignIn = { signIn(it.id) }.takeIf { !hub.readOnly }) }
        if (out.isNotEmpty()) SectionHeader("Other accounts")
        when {
            got != null -> rest.forEach { a ->
                AccountRow(
                    a,
                    accountLine(a, all),
                    onSignIn = { signIn(a.id) }.takeIf { a.state != "in" && !hub.readOnly },
                    onOpen = { opened = a.id }.takeIf { a.state == "in" }
                )
            }
            setup.accountsFailed != null -> NotLoaded(
                "Could not read the accounts",
                small = true,
                raw = setup.accountsFailed,
                onRetry = setup::readAccounts
            )
            else -> Loading("Reading the accounts")
        }
        OpenRouterRow(hub, onRouter)
    }
    all.firstOrNull { it.id == opened && it.state == "in" }?.let { a ->
        AccountSheet(
            a,
            usageOf(usage.data, a.id),
            setup.stayed?.takeIf { it.first == a.id }?.second,
            onSignIn = { signIn(a.id) }.takeIf { !hub.readOnly },
            onSignOut = { setup.signOut(a.id) }.takeIf { !hub.readOnly }
        ) { opened = null }
    }
}

@Composable
private fun OpenRouterRow(hub: Hub, onRouter: () -> Unit) {
    val providers by hub.providers.collectAsStateWithLifecycle()
    val ready = providers.any { it.id == OPENROUTER && it.enabled }
    ListRow(
        "OpenRouter",
        if (ready) "Pay per use" else "Pay per use, needs a key",
        trailing = if (ready || hub.readOnly) null else ({ Button("Add key", onRouter, size = ButtonSize.Sm) }),
        dense = true,
        onClick = onRouter
    )
}

@Composable
private fun SignedOut(a: ClaudeAccount, onSignIn: (() -> Unit)?) {
    var shows by remember { mutableStateOf(false) }
    val n = a.waiting.size
    val waits = if (n == 1) "1 chat waits for it" else "$n chats wait for it"
    ListRow("${a.slot} is signed out", waits.takeIf { n > 0 }, onClick = { shows = true }.takeIf { n > 0 })
    if (onSignIn != null) ButtonRow { Button("Sign in", onSignIn, variant = ButtonVariant.Filled, fill = true) }
    if (shows) {
        Sheet({ shows = false }, "Waits for ${a.slot}", padded = false, full = false) {
            a.waiting.forEach { ListRow(it.title, dense = true) }
        }
    }
}

@Composable
private fun AccountRow(a: ClaudeAccount, line: String, onSignIn: (() -> Unit)?, onOpen: (() -> Unit)?) {
    val room = roomText(a, System.currentTimeMillis())
    val end: (@Composable RowScope.() -> Unit)? = when {
        onSignIn != null -> ({ Button(if (a.install) "Install" else "Sign in", onSignIn, size = ButtonSize.Sm) })
        room.isNotEmpty() -> (
            {
                Text(room, style = Type.meta, color = if (a.fullUntil != null) palette.warn else palette.fgMuted)
            }
            )
        else -> null
    }
    ListRow(a.slot, line, trailing = end, dense = true, onClick = onOpen)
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
    account.email?.let { SettingsRow("Email", value = it) }
    account.org?.let { SettingsRow("Organisation", value = it) }
    val latest = usage?.latest?.copy(models = emptyList(), extra = null)
    limitRows(latest, System.currentTimeMillis()).forEach { r ->
        val left = "${(FULL - r.pct).coerceAtLeast(0)}% left"
        SettingsRow(
            if (r.label == "5-hour") "Next 5 hours" else "This week",
            value = listOf(left, r.text).filter { it.isNotEmpty() }.joinToString(", ")
        )
    }
    account.same?.let { Text(it, style = Type.meta, color = palette.warn) }
    stayed?.let { Text("Not signed out: $it", style = Type.meta, color = palette.err) }
    if (onSignIn != null) {
        ButtonRow {
            Button("Switch account", {
                onDismiss()
                onSignIn()
            }, variant = ButtonVariant.Outlined, fill = true)
        }
    }
    if (onSignOut != null) ButtonRow { Button("Sign out", { asks = true }, fill = true) }
    if (asks && onSignOut != null) {
        ConfirmDialog(
            "Sign out of ${account.slot}?",
            "Its chats wait until you sign in again.",
            "Sign out",
            onSignOut,
            onDismiss = { asks = false }
        )
    }
}
