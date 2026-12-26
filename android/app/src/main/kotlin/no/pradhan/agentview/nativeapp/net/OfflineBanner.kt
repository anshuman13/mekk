package no.pradhan.agentview.nativeapp.net

// How long a drop may last before the page says it.
const val OFFLINE_DELAY_MS = 2000L

// What does not answer, for the line over every page.
enum class Away { No, Network, Mac, Mordin }

// network: the phone has one besides its VPN, which can look connected in flight mode. over: it lasted
// OFFLINE_DELAY_MS.
fun awayNow(connected: Boolean, network: Boolean, mordin: Boolean, over: Boolean): Away = when {
    !over || (connected && mordin) -> Away.No
    connected -> Away.Mordin
    network -> Away.Mac
    else -> Away.Network
}
