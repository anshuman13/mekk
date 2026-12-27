package no.pradhan.agentview.nativeapp.settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Toggle
import io.github.anshuman13.tilework.colors.Themes
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.setDefaultProvider
import no.pradhan.agentview.nativeapp.app.hub.setFeatureUse
import no.pradhan.agentview.nativeapp.app.hub.setLook
import no.pradhan.agentview.nativeapp.app.hub.setTheme
import no.pradhan.agentview.nativeapp.app.menu.MCP_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.openMenu
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.app.push.PushSettings
import no.pradhan.agentview.nativeapp.app.push.rememberPushRow
import no.pradhan.agentview.nativeapp.app.quiet.quietOf
import no.pradhan.agentview.nativeapp.chat.router.RouterPage
import no.pradhan.agentview.nativeapp.codex.setup.Accounts
import no.pradhan.agentview.nativeapp.codex.setup.SignInPage
import no.pradhan.agentview.nativeapp.codex.setup.signedInText
import no.pradhan.agentview.nativeapp.net.Reach
import no.pradhan.agentview.nativeapp.ops.mcpNeedsText
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.ui.themeOf

private const val ACCOUNTS = "accounts"
private const val OPENROUTER = "openrouter"
private const val TEXT = "text"
private const val NOTICES = "notices"
private const val CLOSED = "closed"
private const val FEATURES = "features"

private val THEMES = listOf("" to "System", "light" to "Light", "dark" to "Dark")

// Black and white first, as the desktop has them.
private val LOOKS = listOf(Themes.Ink) + (Themes.all - Themes.Ink)

// The page a setup row opens.
internal fun settingsGroup(page: String?) = if (page == "models") ACCOUNTS else null

// Settings: every setting with its value, in four groups. What has more than a few choices has a page of its own, and a
// sign-in that is under way covers them all.
@Composable
internal fun SettingsScreen(hub: Hub, onBack: () -> Unit, onOrigin: () -> Unit, start: String = "") {
    // The open page after the ones it was opened from, "accounts/openrouter"; empty is Settings itself. A link opens
    // the page `start`, which Back leaves.
    var path by rememberSaveable { mutableStateOf(start) }
    val up = { if (path == start) onBack() else path = path.substringBeforeLast('/', "") }
    val open = { page: String -> path = if (path.isEmpty()) page else "$path/$page" }
    BackHandler(path != start, up)
    // Its fields can hold a key, so only the page is told.
    TellPage { pageText("Settings", path.substringAfterLast('/')) }
    val signing = hub.setup.signing
    if (signing != null) {
        BackHandler(onBack = hub.setup::cancel)
        SignInPage(hub.setup, signing)
    } else {
        when (path.substringAfterLast('/')) {
            ACCOUNTS -> SettingsPage("Accounts", up) { Accounts(hub) { open(OPENROUTER) } }
            OPENROUTER -> RouterPage(hub, up)
            TEXT -> SettingsPage("Text and code", up) { TextSettings(hub) }
            NOTICES -> SettingsPage("Notifications", up) { NoticeSettings(hub) }
            CLOSED -> SettingsPage("When Mekk is closed", up) { PushSettings(hub, usedMac(hub)) }
            FEATURES -> SettingsPage("Feature use", up) { FeatureUse(hub) }
            else -> Column(Modifier.fillMaxSize()) {
                FloatingHeader(onMenu = hub::openMenu)
                ScrolledPage("Settings") {
                    AgentRows(hub, open)
                    PhoneRows(hub, open)
                    RowGroup("Connection", { SettingsRow("Macs", value = usedMac(hub), onClick = onOrigin) })
                    AboutRows(hub) { open(FEATURES) }
                }
            }
        }
    }
}

@Composable
private fun AgentRows(hub: Hub, onPage: (String) -> Unit) {
    val setup = hub.setup
    val connected by hub.connected.collectAsStateWithLifecycle()
    val providers by hub.providers.collectAsStateWithLifecycle()
    val default by hub.defaultProvider.collectAsStateWithLifecycle()
    WhileStarted(connected) { if (connected) setup.readAccounts() }
    val signedIn = signedInText(setup.accounts?.accounts, providers)
    val router = if (providers.any { it.id == OPENROUTER && it.enabled }) "On" else "Off"
    val live by hub.store.state.select { it.session?.mcp }
    val servers = mcpNeedsText(live.orEmpty())
    val offered = providers.filter { it.enabled || it.id == default }.map { it.id to it.label }
    RowGroup(
        "Agents",
        { SettingsRow("Accounts", value = signedIn, onClick = { onPage(ACCOUNTS) }) },
        { ChoiceSetting("New sessions use", offered, default, onPick = hub::setDefaultProvider) },
        { SettingsRow("OpenRouter", value = router, onClick = { onPage(OPENROUTER) }) },
        { SettingsRow("MCP servers", value = servers, onClick = { hub.go(Place(MCP_ROUTE)) }) }
    )
}

@Composable
private fun PhoneRows(hub: Hub, onPage: (String) -> Unit) {
    val theme by hub.theme.collectAsStateWithLifecycle()
    val look by hub.look.collectAsStateWithLifecycle()
    val notices by hub.noticesOn.collectAsStateWithLifecycle()
    val quiet by quietOf(hub.app).now.collectAsStateWithLifecycle()
    val dark = theme == "dark" || (theme.isEmpty() && isSystemInDarkTheme())
    val looks = LOOKS.map { SettingChoice(it.id, it.name, (if (dark) it.dark else it.light).primary) }
    val closed = rememberPushRow(hub, usedMac(hub)).value
    RowGroup(
        "This phone",
        { ChoiceSetting("Theme", THEMES, theme, onPick = hub::setTheme) },
        { ColourSetting("Colours", looks, themeOf(look).id, onPick = hub::setLook) },
        { SettingsRow("Text and code", value = "", onClick = { onPage(TEXT) }) },
        { SettingsRow("Notifications", value = noticesText(notices, quiet), onClick = { onPage(NOTICES) }) },
        { SettingsRow("When Mekk is closed", value = closed, onClick = { onPage(CLOSED) }) }
    )
}

// The name of the Mac in use.
@Composable
internal fun usedMac(hub: Hub): String {
    val named by Reach.named.collectAsStateWithLifecycle()
    return hub.setup.accounts?.mac.orEmpty().ifEmpty { named }
}

@Composable
private fun AboutRows(hub: Hub, onFeatures: () -> Unit) {
    val counts by hub.featureUse.collectAsStateWithLifecycle()
    val hidden by hub.hiddenFeatures.collectAsStateWithLifecycle()
    var turnOff by remember { mutableStateOf(false) }
    val ctx = LocalContext.current
    val version = remember(ctx) {
        runCatching { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName }.getOrNull() ?: "Unknown"
    }
    val counted = Toggle(counts, enabled = !hub.readOnly) { if (it) hub.setFeatureUse(true) else turnOff = true }
    val features = @Composable { SettingsRow("Feature use", value = "", onClick = onFeatures) }
    RowGroup(
        "About",
        { ListRow("Count which features I use", "Kept on the Mac for 90 days", toggle = counted) },
        features.takeIf { counts || hidden.isNotEmpty() },
        { SettingsRow("Version", value = version) }
    )
    if (turnOff) {
        ConfirmDialog(
            "Stop counting features?",
            "The counts so far are deleted.",
            "Stop counting",
            { hub.setFeatureUse(false) },
            onDismiss = { turnOff = false }
        )
    }
}
