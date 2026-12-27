package no.pradhan.agentview.nativeapp.finance.personal

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import io.github.anshuman13.tilework.ChartPoint
import io.github.anshuman13.tilework.ChartSeries
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.LineChart
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.chartColor
import no.pradhan.agentview.nativeapp.finance.ChartRoom
import no.pradhan.agentview.nativeapp.finance.Fact
import no.pradhan.agentview.nativeapp.finance.Facts
import no.pradhan.agentview.nativeapp.finance.kroner
import no.pradhan.agentview.nativeapp.ui.GroupName
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow

private const val PERCENT = 100
private const val YEAR_MONTHS = 12

// No loan runs longer; a term beyond it is a typing error.
private const val MAX_MONTHS = 1200

// What rounding leaves of the last payment.
private const val CENT = 0.01

// A loan as it is paid down: what is left at the start and after each month (desktop `personal/rules.rs`, `loan`).
internal data class Loan(val payment: Double, val interest: Double, val left: List<Double>) {
    val months get() = left.size - 1
}

private fun annuity(balance: Double, rate: Double, years: Double): Double {
    val r = rate / PERCENT / YEAR_MONTHS
    val n = years * YEAR_MONTHS
    return if (r == 0.0) balance / n else balance * r / (1 - (1 + r).pow(-n))
}

// The loan with another rate, which changes the payment and keeps the term, and extra paid every month, which ends it
// sooner. Null without a balance, a rate or a term.
internal fun loan(m: Mortgage, extra: Double = 0.0, otherRate: Double? = null): Loan? {
    val balance = m.balance?.takeIf { it > 0 }
    val years = m.termYears?.takeIf { it > 0 }
    val rate = m.ratePct?.let { max(otherRate ?: it, 0.0) }
    if (balance == null || years == null || rate == null) return null
    val payment = annuity(balance, rate, years) + extra
    val left = mutableListOf(balance)
    var paid = 0.0
    while (left.last() > 0 && left.size <= MAX_MONTHS) {
        val interest = left.last() * rate / PERCENT / YEAR_MONTHS
        val due = left.last() + interest
        paid += interest
        left += (due - min(payment, due)).takeIf { it >= CENT } ?: 0.0
    }
    return Loan(payment, paid, left)
}

private val MONTH_YEAR = DateTimeFormatter.ofPattern("MMMM yyyy", Locale.ENGLISH)

internal fun paidOff(l: Loan, today: String): String =
    LocalDate.parse(today).plusMonths(l.months.toLong()).format(MONTH_YEAR)

private fun points(l: Loan, today: String): List<ChartPoint> {
    val start = LocalDate.parse(today)
    return l.left.mapIndexed { i, left -> ChartPoint(start.plusMonths(i.toLong()).toString(), left) }
}

@Composable
internal fun LoanLeft(l: Loan, today: String) {
    val line = remember(l, today) { points(l, today) }
    GroupName("The loan", true)
    ChartRoom {
        LineChart(
            listOf(ChartSeries("loan", color = chartColor(0), points = line)),
            ::kroner,
            "What is left of the loan, in NOK",
            area = true
        )
    }
}

private val DECIMAL = KeyboardOptions(keyboardType = KeyboardType.Decimal)

// Another payment or another rate, and what it changes. It is gone when the sheet closes.
@Composable
internal fun WhatIfSheet(m: Mortgage, today: String, onClose: () -> Unit) {
    var extra by remember { mutableStateOf("") }
    var rate by remember { mutableStateOf(m.ratePct?.let(::one).orEmpty()) }
    val now = remember(m) { loan(m) }
    val then = remember(m, extra, rate) {
        loan(m, max(readAmount(extra).getOrNull() ?: 0.0, 0.0), readNumber(rate).getOrNull())
    }
    Sheet(onClose, "What if", padded = false, full = false) {
        Column(
            Modifier.padding(horizontal = Tokens.listPad),
            verticalArrangement = Arrangement.spacedBy(Tokens.sp6)
        ) {
            TextField(
                extra,
                { extra = it },
                label = "Pay more each month",
                placeholder = "0",
                singleLine = true,
                keyboardOptions = DECIMAL
            )
            TextField(rate, { rate = it }, label = "Interest rate", singleLine = true, keyboardOptions = DECIMAL)
        }
        if (now != null && then != null) {
            val saved = now.interest - then.interest
            Facts(
                listOf(
                    Fact("Each month", kroner(then.payment)),
                    Fact("Paid off", paidOff(then, today)),
                    Fact(if (saved < 0) "More interest" else "Interest you do not pay", kroner(abs(saved)))
                )
            )
        }
        HintLine("Nothing of this is stored.")
    }
}
