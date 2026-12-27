package no.pradhan.agentview.nativeapp.app.quiet

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.net.Api
import no.pradhan.agentview.nativeapp.net.protocolJson

// What a Mac answers. `waits` says which devices still have older hours, empty when none does.
@Serializable
data class QuietPage(val quiet: Quiet, val waits: String = "")

interface QuietNet {
    // `at` is of the hours the phone has. Null tells the Mac nothing.
    suspend fun read(at: Long?): QuietPage
    suspend fun save(q: Quiet): QuietPage
}

class HttpQuietNet(private val api: Api) : QuietNet {
    private fun page(body: String) = protocolJson.decodeFromString(QuietPage.serializer(), body)

    override suspend fun read(at: Long?) = page(api.get("/api/quiet" + if (at == null) "" else "?at=$at"))

    override suspend fun save(q: Quiet) =
        page(api.post("/api/quiet", protocolJson.encodeToString(Quiet.serializer(), q)))
}
