package no.pradhan.agentview.nativeapp.net

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import java.io.IOException
import kotlin.coroutines.cancellation.CancellationException

class SendFailureTest {
    @Test
    fun onlyANetworkErrorSaysThatTheMacDoesNotAnswer() {
        Reach.mac = "Studio"
        Reach.network = true
        assertEquals(SendFailure("Studio does not answer", away = true), sendFailure(IOException("reset")))
        Reach.network = false
        assertEquals(SendFailure("No network", away = true), sendFailure(IOException("reset")))
        Reach.network = true
        assertEquals(SendFailure("Bad reply"), sendFailure(IllegalStateException("Bad reply")))
        assertEquals(SendFailure("No such chat", refused = true), sendFailure(ApiError("No such chat", 404)))
    }

    @Test
    fun aCancelledScopeIsThrownOn() {
        assertThrows(CancellationException::class.java) { sendFailure(CancellationException("left")) }
    }
}
