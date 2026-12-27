package no.pradhan.agentview.nativeapp.ops

import io.github.anshuman13.tilework.ChartPoint
import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.net.protocolJson
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.pow

private const val TENTHS = 10
private const val TENTHS_D = 10.0
private const val BILLION = 1e9
private const val MILLION = 1e6
private const val THOUSAND = 1e3

// shared/protocol.ts UsageReport.
@Serializable data class UsageWindow(val pct: Double = 0.0, val resetsAt: Long? = null)

@Serializable data class UsageModel(val name: String = "", val pct: Double = 0.0, val resetsAt: Long? = null)

@Serializable data class UsageExtra(
    val enabled: Boolean = false,
    val limit: Double? = null,
    val used: Double? = null,
    val pct: Double? = null,
    val currency: String? = null
)

@Serializable data class UsageLatest(
    val at: Long = 0,
    val fiveHour: UsageWindow? = null,
    val week: UsageWindow? = null,
    val models: List<UsageModel> = emptyList(),
    val extra: UsageExtra? = null
)

@Serializable data class UsagePoint(val at: Long = 0, val fiveHour: Double? = null, val week: Double? = null)

@Serializable data class UsageDay(
    val day: String = "",
    val input: Long = 0,
    val output: Long = 0,
    val cacheWrite: Long = 0,
    val cacheRead: Long = 0
)

@Serializable data class UsageAccount(
    val account: String = "",
    val name: String = "",
    val latest: UsageLatest? = null,
    val series: List<UsagePoint> = emptyList(),
    val days: List<UsageDay> = emptyList()
)

@Serializable data class UsageReport(val accounts: List<UsageAccount> = emptyList())

fun parseUsage(body: String): UsageReport = protocolJson.decodeFromString(UsageReport.serializer(), body)

private const val HOUR = 3_600_000L
private const val FIVE_HOURS = 5 * HOUR
private const val FULL = 100

// Before a tenth of a window the use so far says nothing yet.
private const val TOO_SOON = 10
private const val WEEK = 7 * 24 * HOUR
val TOKEN_KINDS = listOf("cacheRead", "input", "output", "cacheWrite")
val TOKEN_LABEL = mapOf(
    "cacheRead" to "Read again from cache",
    "input" to "Sent",
    "output" to "Written",
    "cacheWrite" to "Saved to cache"
)
private val MODEL_LABEL =
    mapOf("seven_day_opus" to "Opus", "seven_day_sonnet" to "Sonnet", "seven_day_oauth_apps" to "OAuth apps")

private fun num(n: Double) = if (n == Math.floor(n) && !n.isInfinite()) n.toLong().toString() else n.toString()

// What the extra usage row says while it is not turned on; the phone leaves that row out.
internal const val OFF = "off"
private const val EXTRA = "Extra usage"

// text: when it starts again, or when it runs out. hot: it is used up, or will be before it starts again.
data class LimitRow(val label: String, val pct: Int, val text: String, val hot: Boolean = false) {
    val left get() = maxOf(0, FULL - pct)
}
data class UsagePeaks(val fiveHour: List<ChartPoint>, val week: List<ChartPoint>)

fun UsageDay.kind(k: String): Long = when (k) { "input" -> input
    "output" -> output
    "cacheWrite" -> cacheWrite
    else -> cacheRead }

// "at 12:10", or "on Monday 09:00" when that is another day.
private fun moment(at: Long, now: Long, zone: ZoneId): String {
    val day = { ms: Long -> Instant.ofEpochMilli(ms).atZone(zone) }
    val how = if (day(at).toLocalDate() == day(now).toLocalDate()) "'at' HH:mm" else "'on' EEEE HH:mm"
    return day(at).format(DateTimeFormatter.ofPattern(how, Locale.ENGLISH))
}

// When a window of the length `window` is used up if the use goes on as since it began. Null when it lasts until the
// reset, is used up already, or began too short ago to tell.
private fun fullAt(pct: Double, resetsAt: Long?, window: Long, now: Long): Long? {
    if (resetsAt == null || pct <= 0 || pct >= FULL) return null
    val from = resetsAt - window
    val passed = now - from
    val full = from + (passed * FULL / pct).toLong()
    return full.takeIf { passed >= window / TOO_SOON && it in (now + 1)..<resetsAt }
}

private class Limits(val now: Long, val zone: ZoneId) {
    fun row(label: String, pct: Double, resetsAt: Long?, window: Long): LimitRow {
        val full = fullAt(pct, resetsAt, window, now)
        val gone = pct >= FULL
        val again = resetsAt?.let { moment(it, now, zone) }
        val text = when {
            full != null -> "At this pace full ${moment(full, now, zone)}"
            again == null -> ""
            gone -> "Full until ${again.substringAfter(' ')}"
            window == FIVE_HOURS -> "Full again $again"
            else -> "Starts again $again"
        }
        return LimitRow(label, Math.round(pct).toInt(), text, gone || full != null)
    }
}

fun limitRows(latest: UsageLatest?, now: Long, zone: ZoneId = ZoneId.systemDefault()): List<LimitRow> {
    if (latest == null) return emptyList()
    val limits = Limits(now, zone)
    val rows = mutableListOf<LimitRow>()
    latest.fiveHour?.let { rows += limits.row("Next 5 hours", it.pct, it.resetsAt, FIVE_HOURS) }
    latest.week?.let { rows += limits.row("This week", it.pct, it.resetsAt, WEEK) }
    for (m in latest.models) {
        rows += limits.row("${MODEL_LABEL[m.name] ?: m.name}, this week", m.pct, m.resetsAt, WEEK)
    }
    latest.extra?.let { x ->
        val text = if (!x.enabled) {
            OFF
        } else if (x.used != null && x.limit != null) {
            "${num(x.used)} of ${num(x.limit)}" + (
                x.currency?.takeIf {
                    it.isNotEmpty()
                }?.let { " $it" } ?: ""
                )
        } else {
            ""
        }
        val pct = Math.round(x.pct ?: 0.0).toInt()
        rows += LimitRow(EXTRA, pct, text, pct >= FULL)
    }
    return rows
}

// The 7-day line: each local day's highest 5-hour and weekly percent, oldest first; samples without the window are
// skipped (web dayPeaks).
fun dayPeaks(series: List<UsagePoint>, now: Long, zone: ZoneId = ZoneId.systemDefault()): UsagePeaks {
    fun line(pick: (UsagePoint) -> Double?): List<ChartPoint> = series
        .filter { pick(it) != null && it.at >= now - WEEK }
        .groupBy { Instant.ofEpochMilli(it.at).atZone(zone).toLocalDate().toString() }
        .map { (day, pts) -> ChartPoint(day, pts.maxOf { pick(it)!! }) }
        .sortedBy { it.day }
    return UsagePeaks(line { it.fiveHour }, line { it.week })
}

fun dayTotal(d: UsageDay) = TOKEN_KINDS.sumOf { d.kind(it) }

private const val QUARTER = 2.5
private const val HALF = 5.0
private val STEPS = listOf(1.0, 2.0, QUARTER, HALF, TENTHS_D)

// The top of the scale of the bars: 1, 2, 2.5 or 5 and zeros, at least `most`.
fun scaleTop(most: Long): Double {
    if (most <= 0) return 1.0
    val ten = 10.0.pow(floor(log10(most.toDouble())))
    return STEPS.map { it * ten }.firstOrNull { it >= most } ?: most.toDouble()
}

private val UNITS = listOf(BILLION to "billion", MILLION to "million", THOUSAND to "thousand")

// "241 million": whole from 10 on, else with one decimal.
fun tokenWords(n: Long): String {
    val (unit, name) = UNITS.firstOrNull { n >= it.first } ?: return "$n"
    val v = n / unit
    return "${num(if (v >= TENTHS) Math.round(v).toDouble() else Math.round(v * TENTHS) / TENTHS_D)} $name"
}

// "20m" at the top of the scale, and the half of it in the same unit without its letter.
fun scaleTexts(top: Double): Pair<String, String> {
    val (unit, name) = UNITS.firstOrNull { top >= it.first } ?: return num(top) to num(top / 2)
    return "${num(top / unit)}${name.first()}" to num(top / unit / 2)
}

fun tokenTotals(days: List<UsageDay>): Map<String, Long> = TOKEN_KINDS.associateWith { k -> days.sumOf { it.kind(k) } }

fun tokens(n: Long): String {
    fun short(v: Double, unit: String) = num(Math.round(v * TENTHS) / TENTHS_D) + unit
    return if (n >= BILLION) {
        short(
            n / BILLION,
            "B"
        )
    } else if (n >= MILLION) short(n / MILLION, "M") else if (n >= THOUSAND) short(n / THOUSAND, "k") else n.toString()
}

fun axisDay(day: String?): String = day?.let {
    runCatching {
        LocalDate.parse(it).format(DateTimeFormatter.ofPattern("d MMM", Locale.ENGLISH))
    }.getOrDefault(it)
}.orEmpty()

fun barsSummary(days: List<UsageDay>): String {
    val totals = tokenTotals(days)
    val period = if (days.isEmpty()) "" else " from ${axisDay(days.first().day)} to ${axisDay(days.last().day)}"
    val kinds = TOKEN_KINDS.joinToString(", ") { "${TOKEN_LABEL[it]} ${tokenWords(totals[it] ?: 0)}" }
    return "Tokens each day$period: $kinds"
}
