package no.pradhan.agentview.nativeapp.net

import kotlinx.coroutines.flow.MutableStateFlow

// The name of the Mac in use, and whether the phone has a network, for what a failed request says.
object Reach {
    val named = MutableStateFlow("The Mac")
    var mac by named::value

    @Volatile var network = true
}

// Why a request did not get there.
fun notReached() = if (Reach.network) "${Reach.mac} does not answer" else "No network"
