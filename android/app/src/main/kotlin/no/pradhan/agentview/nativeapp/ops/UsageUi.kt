package no.pradhan.agentview.nativeapp.ops

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ChartSeries
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.LineChart
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.chartColor
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.usage
import no.pradhan.agentview.nativeapp.app.menu.SETTINGS_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.openMenu
import no.pradhan.agentview.nativeapp.settings.RowGroup
import no.pradhan.agentview.nativeapp.settings.ScrolledPage
import no.pradhan.agentview.nativeapp.settings.SettingsPage
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.rememberLoad

private const val USAGE_DAYS = 30
private const val WEEK_DAYS = 7
private const val ACCOUNT_KEY = "usageAccount"

// Usage: one account at a time, picked in the tabs (remembered, the first by default; no tabs with one account), with a
// bar for each limit, a chart of the last 7 days and the way to the tokens of each day.
@Composable
internal fun UsageScreen(hub: Hub) {
    val (load, reload) = rememberLoad("usage") { hub.usage(USAGE_DAYS) }
    val now = remember(load.data) { System.currentTimeMillis() }
    val accounts = load.data?.accounts.orEmpty()
    var pick by remember { mutableStateOf(hub.prefs.getString(ACCOUNT_KEY, null)) }
    val shown = accounts.firstOrNull { it.account == pick } ?: accounts.firstOrNull()
    var tokensOpen by rememberSaveable { mutableStateOf(false) }
    if (tokensOpen && shown != null) return TokensPage(shown) { tokensOpen = false }
    Column(Modifier.fillMaxSize()) {
        FloatingHeader(onMenu = hub::openMenu, actions = {
            RoundMore { close ->
                MenuItem("Refresh", "refresh", {
                    close()
                    reload()
                })
            }
        })
        ScrolledPage("Usage") {
            LoadState("the usage", load, reload)
            if (load.data?.accounts?.isEmpty() == true) {
                EmptyState("No account is signed in", small = false) {
                    Button("Sign in", { hub.go(Place(SETTINGS_ROUTE, "accounts")) })
                }
            }
            if (accounts.size > 1) {
                PageTabs(accounts.map { TabItem(it.account, it.name) }, shown?.account.orEmpty()) {
                    pick = it
                    hub.prefs.edit().putString(ACCOUNT_KEY, it).apply()
                }
            }
            if (shown != null) {
                Limits(limitRows(shown.latest, now).filter { it.text != OFF })
                Week(dayPeaks(shown.series, now))
                RowGroup(null, { SettingsRow("Tokens each day", value = "", onClick = { tokensOpen = true }) })
            }
        }
    }
}

@Composable
private fun Limits(rows: List<LimitRow>) {
    if (rows.isEmpty()) return HintLine("No limits sampled yet")
    rows.forEach { LimitLine(it) }
}

@Composable
private fun Week(peaks: UsagePeaks) {
    if (peaks.fiveHour.isEmpty() && peaks.week.isEmpty()) return
    ChartBox("Last 7 days") {
        LineChart(
            listOf(
                ChartSeries("five", "Highest 5 hours", chartColor(0), peaks.fiveHour),
                ChartSeries("week", "Week", chartColor(1), peaks.week)
            ),
            format = { "${Math.round(it)}%" },
            label = "Highest use of the 5 hours and of the week on each of the last 7 days",
            baseline = 0.0
        )
    }
}

@Composable
private fun TokensPage(account: UsageAccount, onBack: () -> Unit) {
    BackHandler(onBack = onBack)
    var span by rememberSaveable { mutableStateOf("$WEEK_DAYS") }
    val days = remember(account, span) { account.days.takeLast(span.toInt()) }
    val totals = remember(days) { tokenTotals(days) }
    SettingsPage("Tokens each day", onBack, where = "Usage") {
        PageTabs(listOf(WEEK_DAYS, USAGE_DAYS).map { TabItem("$it", "$it days") }, span) { span = it }
        TokenDays(days, account.name)
        val kinds = TOKEN_KINDS.map { k ->
            @Composable { SettingsRow(TOKEN_LABEL[k].orEmpty(), value = tokenWords(totals[k] ?: 0)) }
        }
        RowGroup("$span days", kinds)
    }
}
