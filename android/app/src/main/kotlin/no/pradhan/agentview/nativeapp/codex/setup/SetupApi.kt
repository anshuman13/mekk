package no.pradhan.agentview.nativeapp.codex.setup

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.net.Api
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.enc
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ops.openConnectorsBody

private const val SIGN_IN = "/api/signin"

// The setup routes of the server (server/src/http/setup.ts, server/src/agent/signIn.ts).
class SetupApi(private val api: Api) {
    suspend fun rows() = attempt { protocolJson.decodeFromString<List<SetupRow>>(api.get("/api/setup")) }

    suspend fun accounts() = attempt { protocolJson.decodeFromString<ClaudeAccounts>(api.get("/api/setup/accounts")) }

    suspend fun run(path: String) = attempt { api.post(path, "") }

    // Opens the connectors of a Claude account on the Mac.
    suspend fun connectors(account: String) = attempt { api.post("/api/open", openConnectorsBody(account)) }

    // install: puts the provider's program on the Mac first.
    suspend fun signIn(id: String, install: Boolean) = signIn {
        val body = buildJsonObject {
            put("id", id)
            put("install", install)
        }
        api.post(SIGN_IN, body.toString())
    }

    suspend fun signOut(id: String) =
        attempt { api.post("/api/signout", buildJsonObject { put("id", id) }.toString()) }

    suspend fun signInState(id: String) = signIn { api.get("$SIGN_IN?id=${enc(id)}") }

    suspend fun sendCode(id: String, code: String) = signIn {
        val body = buildJsonObject {
            put("id", id)
            put("code", code)
        }
        api.post("$SIGN_IN/code", body.toString())
    }

    suspend fun cancel(id: String) = attempt { api.delete("$SIGN_IN?id=${enc(id)}") }

    private suspend fun signIn(call: suspend () -> String) =
        attempt { protocolJson.decodeFromString<SignIn>(call()) }
}
