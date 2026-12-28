package no.pradhan.agentview.nativeapp.app.hub

import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import no.pradhan.agentview.nativeapp.chat.MessageHit
import no.pradhan.agentview.nativeapp.codex.autopilot.parseGitLog
import no.pradhan.agentview.nativeapp.codex.autopilot.parseRunDiff
import no.pradhan.agentview.nativeapp.net.ChatRun
import no.pradhan.agentview.nativeapp.net.enc
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.workspace.FileHit
import no.pradhan.agentview.nativeapp.workspace.parseDir
import no.pradhan.agentview.nativeapp.workspace.parseFile
import no.pradhan.agentview.nativeapp.workspace.parseSearch
import no.pradhan.agentview.nativeapp.workspace.parseSketches
import no.pradhan.agentview.nativeapp.workspace.parseTerms

// The server reads the screens make, so their paths live in net/ (web: each feature's API file).
fun fileRoute(path: String) = "/api/file?path=${enc(path)}"
suspend fun Hub.readFile(path: String, chat: String = pageChat) = parseFile(api.get(fileRoute(path), chat))
suspend fun Hub.readDir(path: String) = parseDir(read("/api/dir?path=${enc(path)}"))
suspend fun Hub.searchFiles(q: String) = parseSearch(read("/api/search?q=${enc(q)}"))
suspend fun Hub.chatFiles(chat: String): List<String> = protocolJson.decodeFromString(api.get("/api/files", chat))
suspend fun Hub.filesNamed(q: String, chat: String): List<FileHit> =
    protocolJson.decodeFromString(api.get("/api/files/named?q=${enc(q)}", chat))
suspend fun Hub.terminals() = parseTerms(read("/api/terms"))
fun Hub.newTerminal(failure: String, done: (Boolean) -> Unit) = write("/api/terms", "", failure, done)

// A drawn sketch as a page with its pictures, which the server makes first when the sketch changed.
suspend fun Hub.sketchPictures(path: String): String =
    protocolJson.parseToJsonElement(read("/api/sketches/page?path=${enc(path)}")).jsonObject.getValue("html")
        .jsonPrimitive.content

suspend fun Hub.sketches() = parseSketches(read("/api/sketches"))
suspend fun Hub.featureUseCounts() = api.featureUse()
suspend fun Hub.workPage(chat: String, id: String, before: String) = api.workPage(chat, id, before)
suspend fun Hub.subChats(session: String, all: Boolean = false) = api.subChats(session, all)
suspend fun Hub.changedSince(chat: String, review: String) = api.changedSince(chat, review)
suspend fun Hub.rewindPreview(chat: String, id: String) = api.rewindPreview(chat, id)
suspend fun Hub.searchMessages(
    q: String
): List<MessageHit> = protocolJson.decodeFromString(read("/api/sessions/search?q=${enc(q)}"))
suspend fun Hub.runDiff(run: String) = parseRunDiff(read("/api/runs/diff?run=${enc(run)}"))
suspend fun Hub.runCommits(run: ChatRun) = parseGitLog(api.get("/api/git/log?since=${run.startedAt}", run.chatId))
