package no.pradhan.agentview.nativeapp.finance.portfolio

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Chip
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.DateDialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.finance.Account
import no.pradhan.agentview.nativeapp.finance.FinanceData
import no.pradhan.agentview.nativeapp.finance.MoneyRow
import no.pradhan.agentview.nativeapp.finance.TXN_TYPES
import no.pradhan.agentview.nativeapp.finance.Txn
import no.pradhan.agentview.nativeapp.finance.TxnFilter
import no.pradhan.agentview.nativeapp.finance.dayText
import no.pradhan.agentview.nativeapp.finance.factsMenu
import no.pradhan.agentview.nativeapp.finance.filterTxns
import no.pradhan.agentview.nativeapp.ui.GroupName
import java.time.LocalDate
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.util.Locale

private const val MONTH_CHARS = 7
private const val YEAR_CHARS = 4
private val MONTH = DateTimeFormatter.ofPattern("MMMM", Locale.ENGLISH)
private val MONTH_AND_YEAR = DateTimeFormatter.ofPattern("MMMM yyyy", Locale.ENGLISH)

internal fun accountName(a: Account) = a.name.ifEmpty { a.id }

// What the transactions show: the filter, and how many years from the newest one.
@Stable
internal class TxnList(account: MutableState<String>) {
    var filter by mutableStateOf(TxnFilter(account = account.value))
    var years by mutableIntStateOf(1)
    var picking by mutableStateOf(false)
    val isSet get() = filter != TxnFilter()
}

@Composable
internal fun rememberTxnList(account: String): TxnList {
    val first = rememberSaveable { mutableStateOf(account) }
    return remember { TxnList(first) }
}

private fun monthName(month: String, today: String): String =
    runCatching {
        YearMonth.parse(month).format(if (month.take(YEAR_CHARS) == today.take(YEAR_CHARS)) MONTH else MONTH_AND_YEAR)
    }.getOrDefault(month)

// The rows the filter lets through. An exchange shows only when it is asked for.
internal fun shownTxns(txns: List<Txn>, f: TxnFilter): List<Txn> {
    val exchange = f.type == EXCHANGE
    return filterTxns(txns, if (exchange) f.copy(type = "") else f).filter { isExchange(it) == exchange }
}

// One list grouped by month. The search looks in all years; else the earlier ones open at the end.
internal fun LazyListScope.transactions(
    data: FinanceData,
    list: TxnList,
    today: String,
    onOpen: (String) -> Unit
) {
    val rows = shownTxns(data.txns, list.filter)
    val years = rows.map { it.date.take(YEAR_CHARS) }.distinct()
    val shown = if (list.isSet) rows else rows.filter { it.date.take(YEAR_CHARS) in years.take(list.years) }
    item(key = "txns-find") {
        SearchField(list.filter.text, { list.filter = list.filter.copy(text = it) }, "Search all years", raised = true)
        FilterChips(data, list, today)
    }
    if (rows.isEmpty()) {
        val none = if (list.filter.text.isEmpty()) "None of this kind" else "No transactions match"
        item(key = "txns-none") { EmptyState(if (data.txns.isEmpty()) "No transactions yet" else none, small = false) }
        return
    }
    shown.groupBy { it.date.take(MONTH_CHARS) }.entries.forEachIndexed { i, (month, of) ->
        item(key = "month:$month") { GroupName(monthName(month, today), i == 0, Tokens.listPad) }
        items(of, key = { "txn:${it.key}" }) { TxnRow(it, data, today, onOpen) }
    }
    val next = years.getOrNull(list.years)?.takeUnless { list.isSet } ?: return
    item(key = "txns-year") { MoreRow("Show $next", { list.years++ }, start = Tokens.listPad) }
}

@Composable
internal fun TxnRow(t: Txn, data: FinanceData, today: String, onOpen: (String) -> Unit) = MoneyRow(
    txnTitle(t),
    txnLine(t, today),
    txnAmount(t),
    menu = factsMenu(
        t.symbol.takeIf { t.name.isNotEmpty() },
        money(t.amount, t.currency).takeIf { t.currency != "NOK" },
        t.fee.takeIf { it > 0 }?.let { "Fee ${money(it, t.currency)}" },
        data.accounts.firstOrNull { it.id == t.accountId && data.accounts.size > 1 }?.let(::accountName)
    ),
    onClick = stockOf(t)?.let { s -> { onOpen(s) } }
)

// What is filtered by, each a chip that a tap takes off.
@Composable
private fun FilterChips(data: FinanceData, list: TxnList, today: String) {
    val f = list.filter
    val account = data.accounts.firstOrNull { it.id == f.account }?.let(::accountName)
    val chips = listOfNotNull(
        f.type.takeIf { it.isNotEmpty() }?.let { kindName(it) to f.copy(type = "") },
        account?.let { it to f.copy(account = "") },
        f.from.takeIf { it.isNotEmpty() }?.let { "From ${dayText(it, today)}" to f.copy(from = "") },
        f.to.takeIf { it.isNotEmpty() }?.let { "To ${dayText(it, today)}" to f.copy(to = "") }
    )
    if (chips.isEmpty()) return
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
        verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
    ) {
        chips.forEach { (label, without) -> Chip(label, { list.filter = without }, on = true, trailingIcon = "close") }
    }
}

// The kind, the account and the days of what shows. A kind closes the sheet, as it is what most look for.
@Composable
internal fun FilterSheet(data: FinanceData, list: TxnList) {
    val close = { list.picking = false }
    val f = list.filter
    val take = { next: TxnFilter ->
        list.filter = next
        close()
    }
    Sheet(close, "Show", padded = false) {
        ChoiceRow("Everything", checked = f.type.isEmpty(), onClick = { take(f.copy(type = "")) })
        (TXN_TYPES + EXCHANGE).forEach { kind ->
            ChoiceRow(kindName(kind), checked = f.type == kind, onClick = { take(f.copy(type = kind)) })
        }
        if (data.accounts.size > 1) {
            GroupName("Account", false, Tokens.listPad)
            ChoiceRow("All accounts", checked = f.account.isEmpty(), onClick = { take(f.copy(account = "")) })
            data.accounts.forEach { a ->
                ChoiceRow(accountName(a), checked = f.account == a.id, onClick = { take(f.copy(account = a.id)) })
            }
        }
        GroupName("Days", false, Tokens.listPad)
        DayPick("From", f.from) { list.filter = f.copy(from = it) }
        DayPick("To", f.to) { list.filter = f.copy(to = it) }
        HintLine("")
    }
}

@Composable
private fun DayPick(label: String, value: String, onPick: (String) -> Unit) {
    var picking by remember { mutableStateOf(false) }
    SettingsRow(label, value = value.ifEmpty { "Any" }, onClick = { picking = true })
    if (!picking) return
    val pick = { day: String ->
        onPick(day)
        picking = false
    }
    DateDialog(
        runCatching { LocalDate.parse(value) }.getOrDefault(LocalDate.now()),
        "OK",
        "Clear",
        onConfirm = { d -> pick(d?.toString().orEmpty()) },
        onDismissButton = { pick("") },
        onDismiss = { picking = false }
    )
}
