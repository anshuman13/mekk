package no.pradhan.agentview.nativeapp.net

// The name of the Mac in use, and whether the phone has a network, for what a failed request says.
object Reach {
    @Volatile var mac = "The Mac"

    @Volatile var network = true
}

// Why a request did not get there.
fun notReached() = if (Reach.network) "${Reach.mac} does not answer" else "No network"
