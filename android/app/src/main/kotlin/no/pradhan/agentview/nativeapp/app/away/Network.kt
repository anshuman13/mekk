package no.pradhan.agentview.nativeapp.app.away

import android.app.Application
import android.net.ConnectivityManager
import android.net.NetworkCapabilities

// Whether the phone has a network besides a VPN at the start; from then on Hub.network follows it.
@Suppress("DEPRECATION")
internal fun hasNetwork(app: Application): Boolean {
    val manager = app.getSystemService(ConnectivityManager::class.java) ?: return true
    return manager.allNetworks.any { n ->
        val can = manager.getNetworkCapabilities(n) ?: return@any true
        can.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
            can.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
    }
}
