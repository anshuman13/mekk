package no.pradhan.agentview.nativeapp.finance

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.LocalFlatGroups
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.app.menu.openMenu
import no.pradhan.agentview.nativeapp.finance.markets.DetailScreen
import no.pradhan.agentview.nativeapp.finance.markets.MarketActs
import no.pradhan.agentview.nativeapp.finance.markets.MarketData
import no.pradhan.agentview.nativeapp.finance.markets.MarketPage
import no.pradhan.agentview.nativeapp.finance.markets.MarketsTab
import no.pradhan.agentview.nativeapp.finance.markets.SearchSheet
import no.pradhan.agentview.nativeapp.finance.markets.WatchlistPage
import no.pradhan.agentview.nativeapp.finance.markets.WorldView
import no.pradhan.agentview.nativeapp.finance.markets.marketsAsk
import no.pradhan.agentview.nativeapp.finance.markets.namedHoldings
import no.pradhan.agentview.nativeapp.finance.personal.MoneyPage
import no.pradhan.agentview.nativeapp.finance.personal.OverviewLinks
import no.pradhan.agentview.nativeapp.finance.personal.PersonalPage
import no.pradhan.agentview.nativeapp.finance.personal.SlipFile
import no.pradhan.agentview.nativeapp.finance.personal.WorthPart
import no.pradhan.agentview.nativeapp.finance.personal.overview
import no.pradhan.agentview.nativeapp.finance.personal.rememberSlipFile
import no.pradhan.agentview.nativeapp.finance.portfolio.PageActs
import no.pradhan.agentview.nativeapp.finance.portfolio.PortfolioActs
import no.pradhan.agentview.nativeapp.finance.portfolio.PortfolioPage
import no.pradhan.agentview.nativeapp.finance.portfolio.PortfolioView
import no.pradhan.agentview.nativeapp.finance.portfolio.portfolio
import no.pradhan.agentview.nativeapp.finance.portfolio.rememberHoldingList
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.rememberLoad

private const val SYNC_POLL_MS = 2500L

// Finance: your money (OverviewUi.kt), the Interactive Brokers portfolio (PortfolioUi.kt) and the markets
// (MarketsUi.kt) as three tabs, and over them the pages of FinancePage and the page of one stock or instrument.
@Composable
fun FinanceScreen(hub: Hub, now: Long = System.currentTimeMillis()) {
    // On leaving the page, and when the app goes to the background.
    LifecycleStartEffect(hub) { onStopOrDispose { hub.portfolio.set(false) } }
    CompositionLocalProvider(LocalFlatGroups provides true) { FinancePages(hub, now) }
}

// Where the user is: a tab, a page over it, and an instrument over both.
private class FinancePlace(
    tab: MutableState<String>,
    page: MutableState<FinancePage?>,
    account: MutableState<String>,
    symbol: MutableState<String?>
) {
    var tab by tab
    var page by page

    // The one whose page is open, and whose transactions show when they are opened from it.
    var account by account
    var symbol by symbol
}

@Composable
private fun rememberPlace(hub: Hub): FinancePlace {
    val tab = rememberSaveable { mutableStateOf(OVERVIEW) }
    val page = rememberSaveable { mutableStateOf<FinancePage?>(null) }
    val account = rememberSaveable { mutableStateOf("") }
    val symbol = rememberSaveable { mutableStateOf<String?>(null) }
    val place = remember { FinancePlace(tab, page, account, symbol) }
    val link by hub.financeLink.collectAsStateWithLifecycle()
    LaunchedEffect(link) {
        link?.let {
            place.tab = it.financeView ?: OVERVIEW
            place.page = null
            place.symbol = it.symbol
            hub.financeLink.value = null
        }
    }
    return place
}

private class FinanceReloads(
    val money: () -> Unit,
    val market: () -> Unit,
    val world: () -> Unit,
    val personal: () -> Unit
) {
    fun markets() {
        market()
        world()
    }

    fun all() {
        money()
        personal()
        markets()
    }
}

// The page's four requests. personal is only asked for, and only kept, while amounts are shown.
private class FinanceLoads(
    val money: Loaded<FinanceData>,
    val market: Loaded<MarketData>,
    val world: Loaded<WorldView>,
    val personal: Loaded<PersonalPage?>,
    val reload: FinanceReloads
)

@Composable
private fun rememberFinance(hub: Hub, mine: Boolean): FinanceLoads {
    val (money, reloadMoney) = rememberLoad("finance") { hub.finance.summary() }
    val (market, reloadMarket) = rememberLoad("finance-market") { hub.finance.market() }
    val (world, reloadWorld) = rememberLoad("finance-world") { hub.finance.world() }
    val (personal, reloadPersonal) = rememberLoad("finance-personal", mine) {
        if (mine) hub.finance.personal() else null
    }
    PollSync(money.data, money.data?.syncing == true, reloadMoney)
    PollSync(market.data, market.data?.syncing == true, reloadMarket)
    PollSync(world.data, world.data?.syncing == true, reloadWorld)
    val named = remember(money, market.data) {
        val names = market.data?.watchlist.orEmpty()
        money.copy(data = money.data?.let { namedHoldings(it, names) })
    }
    val reload = FinanceReloads(reloadMoney, reloadMarket, reloadWorld, reloadPersonal)
    return FinanceLoads(named, market, world, personal, reload)
}

@Composable
private fun PollSync(data: Any?, syncing: Boolean, reload: () -> Unit) = WhileStarted(data) {
    if (syncing) {
        delay(SYNC_POLL_MS)
        reload()
    }
}

// What the More menu and a tab without data can do. sync takes the tab, because the markets sync on their own.
private class FinanceActs(val show: (Boolean) -> Unit, val sync: (String) -> Unit)

@Composable
private fun rememberActs(hub: Hub, loads: FinanceLoads): FinanceActs {
    val scope = rememberCoroutineScope()
    return FinanceActs(hub.portfolio::set) { tab ->
        if (hub.readOnly) {
            hub.notify(READ_ONLY_SENT)
        } else {
            scope.launch {
                hub.notify(hub.finance.sync(tab == MARKETS).getOrElse { it.message ?: "Sync failed" })
                loads.reload.all()
            }
        }
    }
}

@Composable
private fun FinancePages(hub: Hub, now: Long) {
    val mine by hub.portfolio.shown.collectAsStateWithLifecycle()
    val loads = rememberFinance(hub, mine)
    val acts = rememberActs(hub, loads)
    val place = rememberPlace(hub)
    // Here, as choosing a file puts the app in the background, which hides the amounts and closes Income.
    val slip = rememberSlipFile(hub, loads.reload.personal)
    val page = place.page?.takeIf { mine || !it.mine }
    val symbol = place.symbol
    if (symbol == null) TellPage { financeText(place.tab, page, loads.market.data, loads.world.data) }
    // Keeps where a tab was scrolled to while a page is over it, and a page while a stock is; a page opens at its top.
    val kept = rememberSaveableStateHolder()
    LaunchedEffect(page) { FinancePage.entries.filter { it != page }.forEach { kept.removeState(it.name) } }
    when {
        symbol != null -> DetailScreen(
            hub,
            symbol,
            loads.money.data ?: FinanceData(),
            mine,
            loads.market.data,
            loads.reload.market
        ) { place.symbol = null }
        page != null -> kept.SaveableStateProvider(page.name) {
            PageOver(hub, loads, place, page, slip, now) { acts.sync(PORTFOLIO) }
        }
        else -> kept.SaveableStateProvider("tabs") {
            FinanceTabs(hub, loads, place, acts, now)
        }
    }
}

@Composable
private fun FinanceTabs(hub: Hub, loads: FinanceLoads, place: FinancePlace, acts: FinanceActs, now: Long) {
    val mine by hub.portfolio.shown.collectAsStateWithLifecycle()
    var searching by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize()) {
        FloatingHeader(onMenu = hub::openMenu, shown = { 1f }, title = {
            OneLine("Finance", Modifier.weight(1f, fill = false), style = Type.headline, color = palette.fgStrong)
        }, actions = {
            RoundMore { close ->
                val ask = askText(loads, mine, now)?.takeIf { !hub.readOnly }
                val open = MenuOpens(
                    onAsk = ask?.let { { hub.askCodex(it, "personal") } },
                    onFind = { searching = true },
                    onStatement = { place.page = FinancePage.Statement }
                )
                FinanceMenu(loads, place.tab, mine, acts, open, close)
            }
        })
        PageTabs(FINANCE_TABS, place.tab) { place.tab = it }
        FinanceTab(hub, loads, place, acts, mine, now)
        if (searching) SearchSheet(hub, { searching = false }) { place.symbol = it }
    }
}

@Composable
private fun FinanceTab(
    hub: Hub,
    loads: FinanceLoads,
    place: FinancePlace,
    acts: FinanceActs,
    mine: Boolean,
    now: Long
) {
    val show = { acts.show(true) }
    val open = { p: FinancePage ->
        place.account = ""
        place.page = p
    }
    val stock = { s: String -> place.symbol = s }
    val holdings = rememberHoldingList()
    val end = PaddingValues(bottom = Tokens.sp16)
    when (place.tab) {
        PORTFOLIO -> LazyColumn(Modifier.fillMaxSize(), contentPadding = end) {
            val view = PortfolioView(loads.money, loads.market.data, mine, now)
            portfolio(view, holdings, PortfolioActs(open, show, stock, loads.reload.money))
        }
        MARKETS -> MarketsTab(
            loads.world,
            loads.market,
            MarketActs(stock, open, { hub.notify(it) }, loads.reload::markets)
        )
        else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = end) {
            if (mine) {
                val links = OverviewLinks(open, { place.tab = PORTFOLIO }, loads.reload.personal)
                overview(loads.personal, loads.money.data?.accounts.orEmpty(), localDay(now), links)
            } else {
                hiddenTab("Net worth", WorthPart.entries.map { it.title }, show)
            }
        }
    }
}

// What Ask an agent sends: with amounts hidden it is about the markets only. Null when there is nothing to ask about.
private fun askText(loads: FinanceLoads, mine: Boolean, now: Long): String? {
    val data = loads.money.data?.takeIf { it.accounts.isNotEmpty() } ?: return null
    val world = loads.world.data
    return if (mine || world == null) financeAsk(data, now, !mine) else marketsAsk(world)
}

// What the menu opens. onAsk is null when there is nothing to ask about.
private class MenuOpens(val onAsk: (() -> Unit)?, val onFind: () -> Unit, val onStatement: () -> Unit)

@Composable
private fun ColumnScope.FinanceMenu(
    loads: FinanceLoads,
    tab: String,
    mine: Boolean,
    acts: FinanceActs,
    opens: MenuOpens,
    onClose: () -> Unit
) {
    val syncing = loads.money.data?.syncing == true
    fun item(run: () -> Unit): () -> Unit = {
        onClose()
        run()
    }
    if (mine) {
        MenuItem("Hide amounts", "eye-closed", item { acts.show(false) })
    } else if (tab == MARKETS) {
        // Overview and Portfolio have their own Show button.
        MenuItem("Show amounts", "eye", item { acts.show(true) })
    }
    MenuItem("Find a stock or index", "search", item(opens.onFind))
    MenuItem(if (syncing) "Syncing" else "Sync now", "sync", item { acts.sync(tab) }, enabled = !syncing)
    MenuItem("Load again", "refresh", item(loads.reload::all))
    MenuItem("Upload a statement", "add", item(opens.onStatement))
    if (opens.onAsk != null) MenuItem("Ask an agent", "comment", item(opens.onAsk))
}

// A page over the tabs. Its amounts are gone with it when they are hidden.
@Composable
private fun PageOver(
    hub: Hub,
    loads: FinanceLoads,
    place: FinancePlace,
    page: FinancePage,
    slip: SlipFile,
    now: Long,
    onSync: () -> Unit
) {
    val mine by hub.portfolio.shown.collectAsStateWithLifecycle()
    // The transactions of an account go back to it.
    val up = if (page == FinancePage.Transactions && place.account.isNotEmpty()) FinancePage.Account else page.up
    val back = { place.page = up }
    val open = { p: FinancePage -> place.page = p }
    val stock = { s: String -> place.symbol = s }
    val acts = MarketActs(stock, open, { hub.notify(it) }, loads.reload::markets)
    BackHandler(onBack = back)
    when {
        page == FinancePage.Watchlist -> WatchlistPage(hub, loads.market, mine, acts, back)
        page == FinancePage.Statement -> StatementPage(hub, back, loads.reload::all)
        page.area == FinanceArea.Money ->
            MoneyPage(hub, loads.personal, page, slip, localDay(now), loads.reload.personal, back)
        page.area == FinanceArea.Portfolio -> {
            val view = PortfolioView(loads.money, loads.market.data, mine, now)
            val one = { id: String ->
                place.account = id
                place.page = FinancePage.Account
            }
            PortfolioPage(hub, page, place.account, view, PageActs(back, loads.reload.money, stock, one, open, onSync))
        }
        else -> MarketPage(hub, page, loads.world, loads.market.data, acts, back)
    }
}
