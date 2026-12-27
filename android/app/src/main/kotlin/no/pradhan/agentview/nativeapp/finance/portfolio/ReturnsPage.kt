package no.pradhan.agentview.nativeapp.finance.portfolio

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.BarChart
import io.github.anshuman13.tilework.BarRow
import io.github.anshuman13.tilework.ChartPoint
import io.github.anshuman13.tilework.ChartSeries
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.LineChart
import io.github.anshuman13.tilework.ShareBar
import io.github.anshuman13.tilework.ShareSlice
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.chartColor
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.finance.BigNumber
import no.pradhan.agentview.nativeapp.finance.ChartRoom
import no.pradhan.agentview.nativeapp.finance.Fact
import no.pradhan.agentview.nativeapp.finance.Facts
import no.pradhan.agentview.nativeapp.finance.FinanceData
import no.pradhan.agentview.nativeapp.finance.Periods
import no.pradhan.agentview.nativeapp.finance.SERIES_RANGES
import no.pradhan.agentview.nativeapp.finance.finance
import no.pradhan.agentview.nativeapp.finance.holdingRows
import no.pradhan.agentview.nativeapp.finance.kroner
import no.pradhan.agentview.nativeapp.finance.longDay
import no.pradhan.agentview.nativeapp.finance.markets.Line
import no.pradhan.agentview.nativeapp.finance.markets.MarketData
import no.pradhan.agentview.nativeapp.finance.markets.drawdown
import no.pradhan.agentview.nativeapp.finance.markets.gainBars
import no.pradhan.agentview.nativeapp.finance.markets.indexName
import no.pradhan.agentview.nativeapp.finance.markets.percent
import no.pradhan.agentview.nativeapp.finance.markets.portfolioLine
import no.pradhan.agentview.nativeapp.finance.markets.realisedGain
import no.pradhan.agentview.nativeapp.finance.markets.realisedIn
import no.pradhan.agentview.nativeapp.finance.markets.rebased
import no.pradhan.agentview.nativeapp.finance.markets.sectorShares
import no.pradhan.agentview.nativeapp.finance.markets.taxEstimate
import no.pradhan.agentview.nativeapp.finance.markets.tradeGapNote
import no.pradhan.agentview.nativeapp.finance.nokText
import no.pradhan.agentview.nativeapp.finance.periodWords
import no.pradhan.agentview.nativeapp.finance.signedKroner
import no.pradhan.agentview.nativeapp.finance.slices
import no.pradhan.agentview.nativeapp.finance.summary
import no.pradhan.agentview.nativeapp.finance.tradeGap
import no.pradhan.agentview.nativeapp.finance.valueSeries
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.rememberLoad

private const val START = 100
private const val YEAR_CHARS = 4

// The return beside two indexes, what was gained and lost, and the gain per holding.
@Composable
internal fun Returns(hub: Hub, data: FinanceData, today: String) = Column {
    var range by rememberSaveable { mutableStateOf("1Y") }
    val values = remember(data.snapshots, range, today) { valueSeries(data.snapshots, range, today) }
    ReturnLines(hub, data, range, today)
    Periods(SERIES_RANGES, range) { range = it }
    val rows = remember(data) { holdingRows(data) }
    val gains = rows.mapNotNull { it.gainNok }
    val tax = remember(rows) { taxEstimate(rows.map { it.gainNok }) }
    val drop = remember(values) { drawdown(values) }
    val realised = remember(data.txns) { realisedGain(data.txns) }
    val year = today.take(YEAR_CHARS)
    val days = if (drop.peakDay != null && drop.troughDay != null) {
        "${longDay(drop.peakDay, today)} to ${longDay(drop.troughDay, today)}"
    } else {
        null
    }
    Facts(
        listOfNotNull(
            realisedIn(data.txns, year)?.let { Fact("Realised in $year", signedKroner(it)) },
            Fact("Realised in all years", signedKroner(realised.totalNok)).takeIf { realised.rows.isNotEmpty() },
            Fact("Not realised", signedKroner(tax.gainsNok + tax.lossesNok)).takeIf { gains.isNotEmpty() },
            drop.maxPct?.let { Fact("Largest drop", percent(it), days) },
            drop.currentPct?.takeIf { it < 0 }?.let { Fact("Below the highest day", percent(it)) },
            Fact("Tax if you sold it all", kroner(tax.taxNok), "An estimate, without the share savings account")
                .takeIf { gains.isNotEmpty() }
        )
    )
    val gap = remember(data) { rows.firstNotNullOfOrNull { tradeGap(data, it.symbol) } }
    when {
        gap != null -> HintLine(tradeGapNote(gap))
        realised.skipped > 0 -> HintLine("Realised gain leaves out ${realised.skipped} sells without a known cost")
    }
    GroupName("Gain per holding", true)
    val bars = remember(data) { gainBars(data) }
    ChartRoom {
        BarChart(
            bars.map { b -> (b.symbol.ifEmpty { b.name }).let { BarRow(it, it, b.gainNok) } },
            ::nokText,
            "Gain per holding in NOK"
        )
    }
}

@Composable
private fun ReturnLines(hub: Hub, data: FinanceData, range: String, today: String) {
    val (spy) = rememberLoad("stock", "SPY") { hub.finance.stock("SPY") }
    val (qqq) = rememberLoad("stock", "QQQ") { hub.finance.stock("QQQ") }
    val values = remember(data.snapshots, range, today) { valueSeries(data.snapshots, range, today) }
    val own = remember(values) { portfolioLine(data.snapshots, values, range, today) }
    val lines = remember(own, spy.data, qqq.data, range, today) {
        val all = listOf("Yours" to own.points, "SPY" to spy.data?.bars.orEmpty(), "QQQ" to qqq.data?.bars.orEmpty())
        rebased(all.map { (key, points) -> Line(key, points) }, range, today)
    }
    val source = if (own.source == "twr") "deposits left out" else "deposits count as gains"
    val period = periodWords(range, values.firstOrNull()?.day, today).replaceFirstChar { it.uppercase() }
    val last = lines.first().points.lastOrNull()?.close
    BigNumber(last?.let { percent(it - START) } ?: "-", "$period, $source")
    ChartRoom {
        LineChart(
            lines.mapIndexed { i, l ->
                val points = l.points.map { ChartPoint(it.day, it.close - START) }
                ChartSeries(l.key, indexName(l.key), chartColor(i), points)
            },
            ::percent,
            "Your return beside S&P 500 and Nasdaq 100, $range",
            baseline = 0.0
        )
    }
    val missing = lines.filter { it.points.isEmpty() }
    if (missing.isNotEmpty()) HintLine("No history for ${missing.joinToString(" and ") { indexName(it.key) }} yet")
}

private class Split(val label: String, val rows: List<ShareSlice>)

// How the portfolio is spread: by account, currency and sector.
@Composable
internal fun Allocation(data: FinanceData, market: MarketData?) = Column {
    val splits = remember(data, market) {
        val s = summary(data)
        listOf(
            Split("Accounts", s.byAccount.slices().takeIf { it.size > 1 }.orEmpty()),
            Split("Currencies", s.byCurrency.slices()),
            Split("Sectors", sectorShares(data, market ?: MarketData()).slices())
        ).filter { it.rows.isNotEmpty() }
    }
    if (splits.isEmpty()) HintLine("No holdings with a value")
    splits.forEach { sp ->
        val room = Modifier.fillMaxWidth().padding(horizontal = Tokens.headPad, vertical = Tokens.sp6)
        ShareBar(sp.label, sp.rows, ::nokText, room, min = 1)
    }
}
