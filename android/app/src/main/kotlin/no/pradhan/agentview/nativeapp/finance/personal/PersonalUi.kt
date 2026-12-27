package no.pradhan.agentview.nativeapp.finance.personal

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.CurveLine
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.PairBars
import io.github.anshuman13.tilework.PairRow
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.chartColor
import io.github.anshuman13.tilework.lazyGroup
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.finance.BigNumber
import no.pradhan.agentview.nativeapp.finance.ChartRoom
import no.pradhan.agentview.nativeapp.finance.Fact
import no.pradhan.agentview.nativeapp.finance.Facts
import no.pradhan.agentview.nativeapp.finance.FinancePage
import no.pradhan.agentview.nativeapp.finance.MoneyRow
import no.pradhan.agentview.nativeapp.finance.NotUpdated
import no.pradhan.agentview.nativeapp.finance.Waiting
import no.pradhan.agentview.nativeapp.finance.factsMenu
import no.pradhan.agentview.nativeapp.finance.kroner
import no.pradhan.agentview.nativeapp.finance.longDay
import no.pradhan.agentview.nativeapp.finance.nokText
import no.pradhan.agentview.nativeapp.finance.periodFrom
import no.pradhan.agentview.nativeapp.finance.signedKroner
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.RoundMenu
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import java.text.NumberFormat
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.util.Locale

private const val YEAR_CHARS = 4
private const val MONTH_CHARS = 7
private const val MONTHS = 12
private const val PERCENT = 100

// The pages behind Overview's rows: the home and its loan, cash, pension, the budget, and income.
private val NB = Locale.forLanguageTag("nb-NO")
private fun amount(n: Double?) = if (n == null) "-" else kroner(n)
internal fun one(n: Double): String = NumberFormat.getNumberInstance(NB).apply { maximumFractionDigits = 1 }.format(n)
private fun pct(n: Double?) = if (n == null) "-" else "${one(n)}%"
private val MONTH = DateTimeFormatter.ofPattern("MMMM yyyy", Locale.ENGLISH)
internal fun monthLabel(month: String) = runCatching { YearMonth.parse(month).format(MONTH) }.getOrDefault(month)
private val SHORT_MONTH = DateTimeFormatter.ofPattern("MMM", Locale.ENGLISH)
private fun shortMonth(month: String) =
    runCatching { YearMonth.parse(month).format(SHORT_MONTH) }.getOrDefault(month)
private fun extrasText(p: Payslip) = p.extras.joinToString(", ") { "${it.label} ${amount(it.amount)}" }
private fun from(day: String?, today: String) =
    day?.takeIf { it.isNotEmpty() }?.let { "From ${longDay(it, today)}" }

// Edit callback, null on read-only phones so no edit actions show.
private typealias OnEdit = ((PersonalEdit) -> Unit)?

// What a page of your money opens.
private class MoneyOpens(val onEdit: OnEdit, val onYear: (Int) -> Unit, val onWhatIf: () -> Unit)

@Composable
internal fun MoneyPage(
    hub: Hub,
    load: Loaded<PersonalPage?>,
    page: FinancePage,
    today: String,
    onRetry: () -> Unit,
    onBack: () -> Unit
) {
    var editing by remember { mutableStateOf<PersonalEdit?>(null) }
    var year by remember { mutableStateOf<Int?>(null) }
    var whatIf by remember { mutableStateOf(false) }
    val data = load.data?.data
    val onEdit: OnEdit = { e: PersonalEdit -> editing = e }.takeIf { !hub.readOnly }
    val opens = MoneyOpens(onEdit, { year = it }) { whatIf = true }
    Column(Modifier.fillMaxSize()) {
        WhereHeader(
            null,
            page.under,
            onBack
        ) { if (data != null && onEdit != null) EditAction(hub, page, onEdit, onRetry) }
        if (data == null) {
            Waiting("your money", load.error, onRetry)
        } else {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
                item(key = "title") { LargeTitle(page.title) }
                if (load.error.isNotEmpty()) item(key = "old") { NotUpdated(onRetry) }
                moneyFacts(page, data, today, opens)
            }
        }
    }
    if (data == null) return
    year?.let { y -> YearSheet(data, y, today, onEdit) { year = null } }
    if (whatIf) WhatIfSheet(data.mortgage, today) { whatIf = false }
    editing?.let { PersonalSheet(hub, it, data, { editing = null }, onRetry) }
}

@Composable
private fun RowScope.EditAction(hub: Hub, page: FinancePage, onEdit: (PersonalEdit) -> Unit, onSave: () -> Unit) =
    when (page) {
        FinancePage.Home -> RoundAction("pen", "Edit", { onEdit(PersonalEdit.MortgageEdit) })
        FinancePage.Cash -> RoundAction("plus", "Add account", { onEdit(PersonalEdit.Cash()) })
        FinancePage.Pension -> RoundAction("pen", "Edit", { onEdit(PersonalEdit.PensionEdit) })
        FinancePage.Income -> {
            val slip = rememberSlipFile(hub, onSave)
            RoundMenu("plus", "Add a payslip") { close ->
                MenuItem("Choose a file", "file", {
                    close()
                    slip.choose()
                }, enabled = !slip.busy)
                MenuItem("Type it in", "pen", {
                    close()
                    onEdit(PersonalEdit.Slip())
                })
            }
        }
        else -> RoundAction("pen", "Edit", { onEdit(PersonalEdit.BudgetEdit) })
    }

private fun LazyListScope.moneyFacts(page: FinancePage, data: PersonalData, today: String, opens: MoneyOpens) =
    when (page) {
        FinancePage.Home -> item(key = "home") { HomeFacts(data.mortgage, today, opens.onWhatIf) }
        FinancePage.Cash -> item(key = "cash") { CashFacts(data, today, opens.onEdit) }
        FinancePage.Pension -> item(key = "pension") { PensionFacts(data, today) }
        FinancePage.Income -> income(data, today, opens)
        else -> item(key = "budget") { BudgetFacts(data) }
    }

@Composable
private fun HomeFacts(m: Mortgage, today: String, onWhatIf: () -> Unit) = Column {
    val s = mortgageSplit(m)
    val loan = remember(m) { loan(m) }
    BigNumber(s.equity?.let(::nokText) ?: "-", "Value minus the loan")
    if (loan != null) LoanLeft(loan, today)
    val of = s.ltvPct?.let { "${one(it)}% of the value" }
    Facts(
        listOfNotNull(
            Fact("Value", amount(m.propertyValue), from(m.valueAsOf, today)),
            Fact("Loan", amount(m.balance), listOfNotNull(of, from(m.asOf, today)).joinToString(". ")),
            Fact("Each month", amount(s.payment), s.interest?.let { "${kroner(it)} of it is interest" }),
            Fact("Interest rate", pct(m.ratePct), m.termYears?.let { "${one(it)} years left" }),
            loan?.let { Fact("Paid off", paidOff(it, today), "${kroner(it.interest)} of interest still to pay") }
        )
    )
    if (loan != null) Facts(listOf(Fact("What if", onClick = onWhatIf)))
}

@Composable
private fun PensionFacts(data: PersonalData, today: String) = Column {
    val p = data.pension
    val since = periodFrom("1Y", today).orEmpty()
    val first = data.snapshots.filter { it.day >= since && it.pension > 0 }.minByOrNull { it.day }?.pension
    BigNumber(p.balance?.let(::nokText) ?: "-", from(p.asOf, today))
    Facts(
        listOfNotNull(
            Fact("Your employer pays in", pct(p.ratePct)),
            if (first != null && p.balance != null) Fact("In the past year", signedKroner(p.balance - first)) else null
        )
    )
}

@Composable
private fun CashFacts(data: PersonalData, today: String, onEdit: OnEdit) = Column {
    if (data.cash.isEmpty()) {
        HintLine("No cash accounts yet")
        return@Column
    }
    val c = cashSummary(data)
    BigNumber(nokText(c.total), c.monthsCovered?.let { "Covers ${one(it)} months of outgoings" })
    Facts(
        data.cash.sortedByDescending { it.balance }.map { a ->
            val line = listOfNotNull(a.bank.ifEmpty { null }, from(a.asOf, today)).joinToString(". ")
            Fact(a.name, kroner(a.balance), line, onClick = onEdit?.let { { it(PersonalEdit.Cash(a)) } })
        }
    )
}

@Composable
private fun BudgetFacts(data: PersonalData) = Column {
    val b = budgetSummary(data)
    val left = b.surplus?.takeIf { b.lines.isNotEmpty() }
    val saved = b.savingsRatePct?.takeIf { left != null && left >= 0 }?.let { ", ${one(it)}% of the income" }.orEmpty()
    if (left != null) BigNumber(nokText(left), "Left over in a usual month$saved")
    val average = "The average of the last payslips".takeIf { data.budget.income == null && b.income != null }
    Facts(listOf(Fact("Income", amount(b.income), average), Fact("Outgoings", kroner(b.outgoings))))
    Facts(
        b.lines.sortedByDescending { it.amount }.map { l ->
            val of = b.income?.takeIf { it > 0 }?.let { "${Math.round(l.amount / it * PERCENT)}% of the income" }
            Fact(l.name, kroner(l.amount), of)
        },
        "Outgoings".takeIf { b.lines.isNotEmpty() }
    )
}

private fun LazyListScope.income(data: PersonalData, today: String, opens: MoneyOpens) {
    val totals = incomeTotals(data, today.take(YEAR_CHARS).toInt())
    val newest = totals.years.firstOrNull()
    if (newest == null) {
        item(key = "income-none") { HintLine("No payslips yet") }
        return
    }
    item(key = "income-year") { NewestYear(newest, yearState(newest, data.payslips, today)) }
    if (data.payslips.isNotEmpty()) item(key = "income-chart") { LastMonths(data.payslips) }
    item(key = "income-years") { GroupName("Each year, after tax", true, Tokens.listPad) }
    lazyGroup(totals.years, { "income-year:${it.year}" }) { y ->
        YearRow(y, yearState(y, data.payslips, today)) { opens.onYear(y.year) }
    }
    val slips = data.payslips.sortedByDescending { it.month }
    if (slips.isEmpty()) return
    item(key = "income-months") { GroupName("Payslips", false, Tokens.listPad) }
    lazyGroup(slips, { "payslip:${it.month}" }) { p ->
        PayslipRow(p, opens.onEdit?.let { { it(PersonalEdit.Slip(p)) } })
    }
}

@Composable
private fun NewestYear(y: IncomeTotal, state: YearState) {
    val net = yearNet(y)?.takeIf { state != YearState.Missing }
    val soFar = if (state == YearState.SoFar) " so far" else ""
    if (net == null) {
        BigNumber("Not known", "${yearFrom(y, state)} in ${y.year}")
    } else {
        BigNumber(nokText(net), "After tax in ${y.year}$soFar")
    }
}

// The months of a year: one that is there opens, and one that is not is added.
@Composable
private fun YearSheet(data: PersonalData, year: Int, today: String, onEdit: OnEdit, onClose: () -> Unit) =
    Sheet(onClose, "Payslips in $year", padded = false) {
        val shown = (1..MONTHS).map { "%d-%02d".format(Locale.ROOT, year, it) }.filter { it <= today.take(MONTH_CHARS) }
        val open = onEdit?.let { edit ->
            {
                    slip: Payslip?, month: String ->
                onClose()
                edit(if (slip == null) PersonalEdit.Slip(month = month) else PersonalEdit.Slip(slip))
            }
        }
        shown.forEach { month -> MonthRow(month, data.payslips.firstOrNull { it.month == month }, open) }
    }

@Composable
private fun MonthRow(month: String, slip: Payslip?, onOpen: ((Payslip?, String) -> Unit)?) = ListRow(
    monthLabel(month),
    if (slip == null) "No payslip" else "${amount(slip.net)} after tax",
    state = { if (slip == null && onOpen != null) TileworkIcon("add", "Add it", Tokens.iconSm) },
    onClick = onOpen?.let { { it(slip, month) } }
)

@Composable
private fun LastMonths(payslips: List<Payslip>) = ChartRoom {
    PairBars(
        recentPayslips(payslips).map { PairRow(it.month, shortMonth(it.month), listOf(it.gross, it.net)) },
        listOf(CurveLine("Before tax", chartColor(0)), CurveLine("After tax", chartColor(1))),
        ::kroner,
        "Income before and after tax each month, last 12 months"
    )
}

@Composable
private fun YearRow(y: IncomeTotal, state: YearState, onClick: () -> Unit) {
    val known = state != YearState.Missing
    val rate = if (y.gross != null && y.tax != null && y.gross > 0) "${one(y.tax / y.gross * PERCENT)}%" else null
    val line = if (known) {
        listOfNotNull("${amount(y.gross)} before tax", rate).joinToString(", ")
    } else {
        yearFrom(y, state)
    }
    val value = if (known) yearNet(y)?.let(::kroner) ?: "-" else "Not known"
    MoneyRow(
        y.year.toString(),
        line,
        value,
        menu = if (known) factsMenu("Tax ${amount(y.tax)}", yearFrom(y, state)) else null,
        onClick = onClick
    )
}

@Composable
private fun PayslipRow(p: Payslip, onClick: (() -> Unit)?) = MoneyRow(
    if (p.edited) "${monthLabel(p.month)} · edited" else monthLabel(p.month),
    "${amount(p.gross)} before tax",
    amount(p.net),
    menu = factsMenu(
        p.payDate?.let { "Paid $it" },
        "Tax ${amount(p.tax)}",
        "Base ${amount(p.base)}",
        extrasText(p)
    ),
    onClick = onClick
)
