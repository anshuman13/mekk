package no.pradhan.agentview.nativeapp.finance.portfolio

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.BarChart
import io.github.anshuman13.tilework.BarRow
import io.github.anshuman13.tilework.ButtonsAcross
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.finance.Account
import no.pradhan.agentview.nativeapp.finance.BigNumber
import no.pradhan.agentview.nativeapp.finance.ChartRoom
import no.pradhan.agentview.nativeapp.finance.Fact
import no.pradhan.agentview.nativeapp.finance.Facts
import no.pradhan.agentview.nativeapp.finance.FinanceData
import no.pradhan.agentview.nativeapp.finance.FinancePage
import no.pradhan.agentview.nativeapp.finance.SyncError
import no.pradhan.agentview.nativeapp.finance.Txn
import no.pradhan.agentview.nativeapp.finance.TxnFilter
import no.pradhan.agentview.nativeapp.finance.Waiting
import no.pradhan.agentview.nativeapp.finance.accountSource
import no.pradhan.agentview.nativeapp.finance.dayText
import no.pradhan.agentview.nativeapp.finance.dividendsAndFees
import no.pradhan.agentview.nativeapp.finance.holdingRows
import no.pradhan.agentview.nativeapp.finance.kroner
import no.pradhan.agentview.nativeapp.finance.localDay
import no.pradhan.agentview.nativeapp.finance.longDay
import no.pradhan.agentview.nativeapp.finance.nokText
import no.pradhan.agentview.nativeapp.finance.staleness
import no.pradhan.agentview.nativeapp.finance.summary
import no.pradhan.agentview.nativeapp.finance.syncErrorHint
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import java.text.NumberFormat
import java.util.Locale

private const val QTY_DECIMALS = 4
private const val LATEST = 5
private const val YEAR_CHARS = 4
private const val YEARS = 6

private val NB = Locale.forLanguageTag("nb-NO")
internal fun qty(n: Double): String =
    NumberFormat.getNumberInstance(NB).apply { maximumFractionDigits = QTY_DECIMALS }.format(n)
internal fun price(n: Double): String =
    NumberFormat.getNumberInstance(NB).apply { maximumFractionDigits = 2 }.format(n)
internal fun money(n: Double, currency: String) = "${price(n)} $currency"

// What the pages behind Portfolio can do.
internal class PageActs(
    val onBack: () -> Unit,
    val onRetry: () -> Unit,
    val onStock: (String) -> Unit,
    val onAccount: (String) -> Unit,
    val onPage: (FinancePage) -> Unit,
    val onSync: () -> Unit
)

// The pages behind Portfolio: transactions, returns, allocation, dividends and fees, the accounts and one account.
@Composable
internal fun PortfolioPage(hub: Hub, page: FinancePage, account: String, view: PortfolioView, acts: PageActs) {
    val data = view.load.data
    val own = data?.accounts?.firstOrNull { it.id == account }
    val list = rememberTxnList(if (page == FinancePage.Transactions) account else "")
    Column(Modifier.fillMaxSize()) {
        WhereHeader(null, page.under, acts.onBack) {
            if (page == FinancePage.Transactions && data != null) {
                RoundAction("filter", "Filter", { list.picking = true })
            }
        }
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            val name = own?.takeIf { page == FinancePage.Account }?.let(::accountName)
            item(key = "title") { LargeTitle(name ?: page.title) }
            if (data == null) {
                item(key = "wait") { Waiting("your portfolio", view.load.error, acts.onRetry) }
            } else {
                pageRows(hub, page, PageData(data, own, list), view, acts)
            }
        }
        if (page == FinancePage.Accounts) AccountButtons(data?.syncing == true, acts)
    }
    if (list.picking && data != null) FilterSheet(data, list)
}

private class PageData(val all: FinanceData, val account: Account?, val list: TxnList)

private fun LazyListScope.pageRows(
    hub: Hub,
    page: FinancePage,
    of: PageData,
    view: PortfolioView,
    acts: PageActs
) {
    val today = localDay(view.now)
    when (page) {
        FinancePage.Accounts -> item(key = "accounts") { Accounts(of.all, view.mine, view.now, acts) }
        FinancePage.Account -> of.account?.let { oneAccount(it, of.all, view, acts) }
        FinancePage.Transactions -> transactions(of.all, of.list, today, acts.onStock)
        FinancePage.Returns -> item(key = "returns") { Returns(hub, of.all, today) }
        FinancePage.Allocation -> item(key = "allocation") { Allocation(of.all, view.market) }
        else -> item(key = "dividends") { Dividends(of.all, today) }
    }
}

@Composable
private fun AccountButtons(syncing: Boolean, acts: PageActs) = ButtonsAcross(
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)
) {
    FootButton(if (syncing) "Syncing" else "Sync now", acts.onSync, enabled = !syncing)
    FootButton("Upload a statement", { acts.onPage(FinancePage.Statement) }, filled = true)
}

private fun isLate(a: Account, now: Long) = a.lastError != null || staleness(a.updatedAt, now).stale

@Composable
private fun Accounts(data: FinanceData, mine: Boolean, now: Long, acts: PageActs) = Column {
    val errors = data.accounts.mapNotNull { it.lastError?.message }.distinct()
    Facts(errors.map { Fact(it, line = syncErrorHint(it).ifEmpty { null }) })
    if (data.accounts.isEmpty()) EmptyState("No accounts yet", hint = "They come with the first statement or sync.")
    val shares = summary(data).byAccount.associateBy { it.key }
    Facts(
        data.accounts.map { a ->
            val worth = shares[a.id]?.let { kroner(it.valueNok) } ?: "No holdings"
            val open = { acts.onAccount(a.id) }
            Fact(
                accountName(a),
                if (mine) worth else "",
                sourceLine(a, now),
                warn = isLate(a, now),
                onClick = open.takeIf { mine }
            )
        }
    )
}

private fun sourceLine(a: Account, now: Long) = if (a.lastError == null) {
    accountSource(a, now)
} else {
    "Not read since ${dayText(localDay(a.updatedAt), localDay(now))}"
}

private fun why(e: SyncError) = listOf(
    e.message,
    syncErrorHint(e.message)
).filter { it.isNotEmpty() }.joinToString(". ")

// What was paid in less what was taken out, in all years. Null when a sum has no value in NOK.
internal fun paidIn(txns: List<Txn>, account: String): Double? {
    val moved = txns.filter { it.accountId == account && (it.type == "deposit" || it.type == "withdrawal") }
    return moved.takeIf { it.isNotEmpty() && it.all { t -> t.amountNok != null } }?.sumOf { it.amountNok ?: 0.0 }
}

private fun LazyListScope.oneAccount(a: Account, data: FinanceData, view: PortfolioView, acts: PageActs) {
    val today = localDay(view.now)
    val worth = summary(data).byAccount.firstOrNull { it.key == a.id }?.valueNok
    val txns = shownTxns(data.txns, TxnFilter(account = a.id))
    val first = data.txns.filter { it.accountId == a.id }.minOfOrNull { it.date }
    item(key = "account") {
        BigNumber(worth?.let(::nokText) ?: "No holdings", accountSource(a, view.now))
        a.lastError?.let { HintLine(why(it), error = true) }
        Facts(
            listOfNotNull(
                paidIn(data.txns, a.id)?.let { Fact("Paid in, all years", kroner(it)) },
                first?.let { Fact("Transactions from", longDay(it, today)) },
                Fact("Account number", a.id).takeIf { a.name.isNotEmpty() && a.name != a.id }
            )
        )
    }
    val rows = holdingRows(data).filter { it.accountId == a.id }
    if (rows.isNotEmpty()) item(key = "account-holdings") { GroupName("Holdings", true, Tokens.listPad) }
    items(rows, key = { "holding:${it.symbol.ifEmpty { it.name }}" }) {
        HoldingLine(it, data.copy(accounts = listOf(a)), view.market, acts.onStock)
    }
    if (txns.isEmpty()) return
    item(key = "account-txns") { GroupName("Latest transactions", rows.isEmpty(), Tokens.listPad) }
    items(txns.take(LATEST), key = { "txn:${it.key}" }) { TxnRow(it, data, today, acts.onStock) }
    item(key = "account-all") {
        Facts(listOf(Fact("All transactions", onClick = { acts.onPage(FinancePage.Transactions) })))
    }
}

@Composable
private fun Dividends(data: FinanceData, today: String) = Column {
    val df = dividendsAndFees(data)
    val year = today.take(YEAR_CHARS)
    val now = df.years.firstOrNull { it.year == year }
    BigNumber(nokText(now?.dividendsNok ?: 0.0), "Dividends in $year", df.note.ifEmpty { null })
    val years = df.years.filter { it.dividendsNok != 0.0 }.take(YEARS)
    if (years.isNotEmpty()) {
        ChartRoom {
            BarChart(
                years.map { BarRow(it.year, it.year, it.dividendsNok) },
                ::kroner,
                "Dividends each year",
                plain = true
            )
        }
    }
    df.years.forEachIndexed { i, y ->
        val costs = listOf("Tax" to y.taxNok, "Fees" to y.feesNok, "Interest paid" to y.interestNok)
        val known = costs.filter { Math.round(it.second) != 0L }
        if (i == 0) {
            Facts(known.map { (name, n) -> Fact(name, kroner(n)) }, y.year.takeIf { known.isNotEmpty() })
        }
    }
    val earlier = df.years.drop(1)
    if (earlier.isNotEmpty()) {
        Facts(
            earlier.map { y ->
                val line = "Tax ${kroner(y.taxNok)}, fees ${kroner(y.feesNok)}, interest ${kroner(y.interestNok)}"
                Fact(y.year, kroner(y.dividendsNok), line)
            },
            "Earlier years"
        )
    }
    Facts(
        df.byInstrument.map { d ->
            val line = "${plural(d.count, "payment")}, last ${dayText(d.lastDate, today)}"
            Fact(d.name.ifEmpty { d.symbol }, kroner(d.dividendsNok), line)
        },
        "In all years".takeIf { df.byInstrument.isNotEmpty() }
    )
}
