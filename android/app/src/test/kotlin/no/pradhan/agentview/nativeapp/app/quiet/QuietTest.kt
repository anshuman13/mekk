package no.pradhan.agentview.nativeapp.app.quiet

import android.app.AlarmManager
import android.app.Application
import android.content.Context
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.File
import java.time.Instant
import java.time.OffsetDateTime
import java.time.ZoneId

private val OSLO = ZoneId.of("Europe/Oslo")

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class QuietTest {
    private val app: Application = RuntimeEnvironment.getApplication()

    private fun millis(iso: String) = OffsetDateTime.parse(iso).toInstant().toEpochMilli()

    @Test fun theNightIsTheSameAsOnTheMac() {
        for (c in Json.parseToJsonElement(File("../../shared/fixtures/quiet-nights.json").readText()).jsonArray) {
            val case = c.jsonObject
            val name = case.getValue("name").jsonPrimitive.content
            val (from, to) = case.getValue("quiet").jsonArray.map { it.jsonPrimitive.int }
            val q = DEFAULT_QUIET.copy(on = "off" !in case, from = from, to = to)
            val now = millis(case.getValue("now").jsonPrimitive.content)
            assertEquals(name, case.getValue("night").jsonPrimitive.content == "true", atNight(q, now, OSLO))
            val last = (case["last"] as? JsonArray)?.map { millis(it.jsonPrimitive.content) }
            assertEquals(name, last, lastNight(q, now, OSLO)?.let { listOf(it.from, it.to) })
        }
    }

    @Test fun theAlarmIsAtTheNextTurn() {
        fun turn(iso: String) = nextTurn(DEFAULT_QUIET, millis(iso), OSLO)?.let { Instant.ofEpochMilli(it) }
        assertEquals(Instant.parse("2027-01-13T21:00:00Z"), turn("2027-01-13T12:00:00+01:00"))
        assertEquals(Instant.parse("2027-01-14T06:00:00Z"), turn("2027-01-13T22:00:00+01:00"))
        // The day the clocks change.
        assertEquals(Instant.parse("2027-03-28T20:00:00Z"), turn("2027-03-28T07:00:00+02:00"))
        quietOf(app).change { it.copy(ring = true) }
        assertEquals(1, shadowOf(app.getSystemService(AlarmManager::class.java)).scheduledAlarms.size)
    }

    private fun after(old: String?): Quiet {
        val prefs = app.getSharedPreferences("agentview", Context.MODE_PRIVATE)
        prefs.edit().clear().apply { if (old != null) putString("quietHours", old) }.commit()
        QuietStore(app) {}
        return QuietStore(app) {}.now.value
    }

    @Test fun theHoursYouChoseBeforeAreTakenOver() {
        assertEquals(DEFAULT_QUIET, after(null))
        assertEquals(DEFAULT_QUIET.copy(from = 20, to = 8, at = 1), after("20:00-08:00"))
        assertEquals(DEFAULT_QUIET.copy(on = false, at = 1), after(""))
    }

    private class Mac(var has: Quiet, var away: Boolean = false) : QuietNet {
        var phone = -1L

        private fun page() = if (away) error("away") else QuietPage(has, "")

        override suspend fun read(at: Long?) = page().also { if (at != null) phone = at }

        override suspend fun save(q: Quiet): QuietPage {
            page()
            if (q.at > has.at) has = q
            phone = q.at
            return page()
        }
    }

    @Test fun hoursSetWithoutAConnectionArriveLaterAndTheNewestWins() = runBlocking {
        val store = QuietStore(app) {}
        val mac = Mac(DEFAULT_QUIET, away = true)
        store.change(100) { it.copy(from = 23) }
        assertEquals(true, runCatching { store.sync(mac) }.isFailure)
        mac.away = false
        store.sync(mac)
        assertEquals(23 to 100L, mac.has.from to mac.has.at)

        mac.has = mac.has.copy(from = 21, at = 200)
        store.sync(mac)
        assertEquals(21 to 200L, store.now.value.from to mac.phone)
        // This phone's clock is behind.
        store.change(50) { it.copy(from = 20) }
        store.sync(mac)
        assertEquals(20 to 201L, mac.has.from to mac.has.at)
    }
}
