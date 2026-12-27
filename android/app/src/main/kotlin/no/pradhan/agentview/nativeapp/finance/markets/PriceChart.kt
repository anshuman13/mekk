package no.pradhan.agentview.nativeapp.finance.markets

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.ChartMarker
import io.github.anshuman13.tilework.ChartPoint
import io.github.anshuman13.tilework.ChartSeries
import io.github.anshuman13.tilework.Chip
import io.github.anshuman13.tilework.LineChart
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.chartColor
import no.pradhan.agentview.nativeapp.finance.ChartRoom
import no.pradhan.agentview.nativeapp.finance.Periods

private const val START = 100
private val LONG_RANGES = setOf("5Y", "10Y")

// Weekly points on the ranges over 2Y, so the chart stays under about 550 points.
internal fun scalePoints(range: String, bars: List<Bar>) = if (range in LONG_RANGES) weeklyPoints(bars) else bars

// A price over a period; against is the price and an index from the first day both have.
internal class PriceLine(
    val symbol: String,
    val points: List<Bar>,
    val range: String,
    val log: Boolean,
    val against: List<Line>? = null,
    val markers: List<ChartMarker> = emptyList()
) {
    // A long period only, and not beside an index.
    val onLog get() = log && range in LONG_RANGES && against == null
}

// The price line over its periods, and a chip for the index beside it or the log scale, which a tap takes off.
@Composable
internal fun PriceHistory(
    p: PriceLine,
    format: (Double) -> String,
    onRange: (String) -> Unit,
    onPlain: () -> Unit = {},
    onLinear: () -> Unit
) = Column {
    ChartRoom { if (p.against == null) OneLine(p, format) else TwoLines(p, p.against) }
    Periods(STOCK_RANGES, p.range, onRange)
    val with = p.against?.let { "With ${indexName(it.last().key)}" }
    if (with != null) TakeOff(with, onPlain) else if (p.onLog) TakeOff("Log scale", onLinear)
}

@Composable
private fun TakeOff(label: String, onClick: () -> Unit) =
    Row(Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp4)) {
        Chip(label, onClick, on = true, trailingIcon = "close")
    }

@Composable
private fun OneLine(p: PriceLine, format: (Double) -> String) {
    val points = scalePoints(p.range, p.points).map { ChartPoint(it.day, it.close) }
    LineChart(
        listOf(ChartSeries(p.symbol, color = chartColor(0), points = points)),
        format,
        "${p.symbol} closes, ${p.range}${if (p.onLog) ", log scale" else ""}",
        markers = p.markers,
        log = p.onLog,
        area = !p.onLog
    )
}

@Composable
private fun TwoLines(p: PriceLine, both: List<Line>) = LineChart(
    both.mapIndexed { i, l ->
        val points = scalePoints(p.range, l.points).map { ChartPoint(it.day, it.close - START) }
        ChartSeries("$i", if (i == 0) p.symbol else indexName(l.key), chartColor(i), points)
    },
    ::percent,
    "${p.symbol} beside ${indexName(both.last().key)}, ${p.range}",
    markers = p.markers,
    baseline = 0.0
)
