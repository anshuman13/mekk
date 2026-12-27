package no.pradhan.agentview.nativeapp.app.quiet

import android.app.Application
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.AppState
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.knownMacs
import no.pradhan.agentview.nativeapp.app.macName
import no.pradhan.agentview.nativeapp.app.push.pushOf
import no.pradhan.agentview.nativeapp.app.push.sameAddress
import no.pradhan.agentview.nativeapp.app.quickHttp
import no.pradhan.agentview.nativeapp.net.Api
import no.pradhan.agentview.nativeapp.net.attempt

internal suspend fun Hub.syncQuiet(): Boolean =
    attempt { quietOf(app).sync(HttpQuietNet(api), readOnly) }.isSuccess

// Kept on the phone at once. A Mac that does not answer gets it at the next connect.
fun Hub.setQuiet(edit: (Quiet) -> Quiet) {
    if (!writes.allowed()) return
    viewModelScope.launch(Dispatchers.IO) {
        val store = quietOf(app)
        store.change(edit = edit)
        val mac = macName(knownMacs(), origin.value)
        if (!syncQuiet()) store.waits.value = "$mac still has the old hours. It takes the new ones when it is back."
    }
}

// Tells the Mac that sent the hours in a push that the phone has them.
fun tellHours(app: Application, mac: String) {
    val known = pushOf(app).state.value.places.firstOrNull { sameAddress(it.url, mac) }?.url
    if (known == null || AppState.readOnly) return
    CoroutineScope(Dispatchers.IO).launch {
        attempt { HttpQuietNet(Api({ known }, quickHttp)).read(quietOf(app).now.value.at) }
    }
}
