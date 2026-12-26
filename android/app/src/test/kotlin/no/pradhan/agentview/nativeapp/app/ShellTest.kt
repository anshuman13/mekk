package no.pradhan.agentview.nativeapp.app

import no.pradhan.agentview.nativeapp.codex.CODEX_TABS
import no.pradhan.agentview.nativeapp.codex.rootOf
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.net.awayNow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ShellTest {
    @Test fun aPhoneWithoutANetworkBlamesNoMac() {
        // In flight mode the VPN can still look connected, so network does not count it.
        assertEquals(Away.Network, awayNow(connected = false, network = false, mordin = false, over = true))
        assertEquals(Away.Mac, awayNow(connected = false, network = true, mordin = false, over = true))
        assertEquals(Away.Mordin, awayNow(connected = true, network = true, mordin = false, over = true))
        assertEquals(Away.No, awayNow(connected = true, network = false, mordin = true, over = true))
        assertEquals(Away.No, awayNow(connected = false, network = false, mordin = false, over = false))
    }

    @Test fun onlyMordinsPagesWaitForHisMac() {
        val his = listOf(Tab.Codex.route, Tab.Tasks.route, Tab.Meetings.route, "meeting:work:1", "wiki", "more/memory")
        assertEquals(his, his.filter { showsMordin(Place(it)) })
        val others = listOf(Tab.Sessions.route, CHAT_ROUTE, NEW_ROUTE, "more/files", "more/settings")
        assertEquals(emptyList<String>(), others.filter { showsMordin(Place(it)) })
    }

    @Test fun parsesDeepLinks() {
        assertEquals(DeepLink(view = "github"), parseDeepLink("agentview://open?view=github"))
        assertEquals(DeepLink(chat = "a b"), parseDeepLink("agentview://open?chat=a%20b&beside=x"))
        assertEquals(DeepLink(session = "s1", page = "deploy"), parseDeepLink("http://h:7777/?session=s1&page=deploy"))
        assertEquals(DeepLink(chat = "c", slug = "s"), parseDeepLink("agentview://open?chat=c&slug=s&page=nope"))
        assertEquals(
            DeepLink(page = "finance", symbol = "NVDA"),
            parseDeepLink("agentview://open?page=finance&symbol=nvda")
        )
        assertEquals(
            DeepLink(page = "finance", financeView = "markets"),
            parseDeepLink("agentview://open?page=finance&view=watchlist")
        )
        assertEquals(
            DeepLink(page = "finance", financeView = "portfolio"),
            parseDeepLink("agentview://open?page=finance&view=portfolio")
        )
        assertEquals(
            DeepLink(page = "finance", financeView = "overview"),
            parseDeepLink("agentview://open?page=finance&view=personal")
        )
        assertEquals(DeepLink(page = "finance"), parseDeepLink("agentview://open?page=finance&view=other"))
        assertEquals(
            DeepLink(page = "finance", symbol = "VIX.CBOE"),
            parseDeepLink("agentview://open?page=finance&symbol=VIX.CBOE")
        )
        assertEquals(
            DeepLink(page = "finance", symbol = "SPY", financeView = "markets"),
            parseDeepLink("http://h:7777/?page=finance&view=watchlist&symbol=SPY")
        )
        assertEquals(
            DeepLink(view = "watchlist", page = "travel"),
            parseDeepLink("agentview://open?page=travel&view=watchlist&symbol=X")
        )
        assertEquals(Place("more/finance"), placeFor(DeepLink(page = "finance", symbol = "NVDA"), HOME))
        assertNull(parseDeepLink("agentview://open?page=nope"))
        assertNull(parseDeepLink("agentview://open"))
        assertNull(parseDeepLink(null))
    }

    private fun routeOf(link: DeepLink) = placeFor(link, Place(CHAT_ROUTE, "c"))?.route

    // Notifications, the waiting widget, the shortcuts (pinned ones too) and Share use these links.
    @Test fun oldLinksOpenWhatTheyDid() {
        val opens = mapOf(
            "view=assistant" to "assistant",
            "action=add-task" to "assistant",
            "action=new-chat" to NEW_ROUTE,
            "view=chats" to "sessions",
            "view=sessions" to "sessions",
            "view=agents" to "chat",
            "view=explorer" to "more/files",
            "view=changes" to "more/changes",
            "view=github" to "more/github",
            "chat=c" to "chat",
            "session=s" to "chat",
            "page=finance&symbol=NVDA" to "more/finance",
            "page=sketches&slug=a.html" to "more/sketches",
            "view=zzz" to null
        ) + PAGE_IDS.associate { "page=$it" to "more/$it" }
        for ((query, route) in opens) {
            assertEquals(query, route, parseDeepLink("agentview://open?$query")?.let(::routeOf))
        }
        assertEquals("sessions", parseDeepLink(SESSIONS_LINK)?.let(::routeOf))
        assertEquals("chat", parseDeepLink(chatLink("a b"))?.let(::routeOf))
    }

    @Test fun everyMordinTabHasItsOwnPage() {
        assertEquals(listOf("overview", "tasks", "meetings"), CODEX_TABS.map { rootOf(it).key })
    }
}
