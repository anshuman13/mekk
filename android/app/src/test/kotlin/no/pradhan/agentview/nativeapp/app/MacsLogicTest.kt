package no.pradhan.agentview.nativeapp.app

import org.junit.Assert.assertEquals
import org.junit.Test

class MacsLogicTest {
    @Test fun listsTheMacInUseThenTheOthers() {
        val body = """{"hostname":"Odas-Mac-mini","urls":["http://100.1.1.1:7777"],"running":1,"macs":[{"name":"Anshumans-MacBook-Pro","url":"http://mbp.netbird.cloud:7777","running":2,"self":false},{"name":"x"}]}"""
        assertEquals(
            listOf(
                MacOption("Odas-Mac-mini", "http://100.1.1.1:7777"),
                MacOption("Anshumans-MacBook-Pro", "http://mbp.netbird.cloud:7777")
            ),
            parseMacs(body, "http://100.1.1.1:7777"),
        )
    }

    private val studio = MacOption("Studio", "http://studio.example.com:7777")
    private val laptop = KnownMac("Laptop", "http://laptop.example.com:7777")

    @Test fun aMacKeepsItsPlaceWithANewAddress() {
        val old = "http://old.example.com:7777"
        val known = knownAfter(listOf(laptop, KnownMac("Studio", old)), listOf(studio), 9)
        assertEquals(listOf(laptop, KnownMac("Studio", studio.url, seen = 9, was = listOf(old))), known)
        assertEquals("Laptop", macName(listOf(laptop), laptop.url))
    }
}
