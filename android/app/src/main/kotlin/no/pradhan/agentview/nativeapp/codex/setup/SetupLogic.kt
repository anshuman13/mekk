package no.pradhan.agentview.nativeapp.codex.setup

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.chat.account.untilTime
import no.pradhan.agentview.nativeapp.net.ApiError
import no.pradhan.agentview.nativeapp.net.ProviderOption
import no.pradhan.agentview.nativeapp.ops.UsageAccount
import no.pradhan.agentview.nativeapp.ui.loadErrorText

// What Mekk still needs (shared/workspace/setup.ts) and the steps of a sign-in, the same as the desktop's
// (desktop/app/src/hub/setup/rules.rs).

@Serializable
data class SetupAction(val label: String, val kind: String, val value: String = "")

@Serializable
data class SetupRow(val id: String, val state: String, val text: String, val action: SetupAction? = null)

// toString leaves the email out, so it cannot end up in a log.
@Serializable
data class ClaudeAccount(
    val id: String,
    val slot: String,
    val state: String = "none",
    val email: String? = null,
    val org: String? = null,
    val same: String? = null,
    val fullUntil: Long? = null,
    val left: Left? = null,
    // The chats and routines that go on once it is signed in again.
    val waiting: List<WaitingChat> = emptyList(),
    // Its program is not on the Mac yet.
    val install: Boolean = false
) {
    override fun toString() = "ClaudeAccount($id, $state)"
}

// What is left of the next 5 hours and the week, in percent.
@Serializable
data class Left(val hours: Int? = null, val week: Int? = null)

@Serializable
data class WaitingChat(val id: String, val title: String = "", val routine: Boolean = false)

// How many chats and routines a signed out account holds up.
fun waitsLine(waiting: List<WaitingChat>): String {
    val (routines, chats) = waiting.partition { it.routine }
    val count = { n: Int, one: String -> if (n == 0) null else "$n $one${if (n == 1) "" else "s"}" }
    val what = listOfNotNull(count(chats.size, "chat"), count(routines.size, "routine")).joinToString(" and ")
    return if (waiting.size == 1) "$what waits for it" else "$what wait for it"
}

// codex: the ChatGPT account.
@Serializable
data class ClaudeAccounts(
    val mac: String = "",
    val accounts: List<ClaudeAccount> = emptyList(),
    val codex: ClaudeAccount? = null
)

// What is left of the window that ends first, only for an account that can be used.
fun roomText(a: ClaudeAccount, now: Long): String = when {
    a.state != "in" -> ""
    a.fullUntil != null -> "Full until ${untilTime(a.fullUntil, now)}"
    else -> listOfNotNull(a.left?.hours, a.left?.week).minOrNull()?.let { "$it% left" }.orEmpty()
}

// The line under an account's name. The organisation is there only when another account has the same email, because
// then it is what tells them apart.
fun accountLine(account: ClaudeAccount, all: List<ClaudeAccount>): String {
    val twice = account.email != null && all.count { it.email == account.email } > 1
    val who = listOfNotNull(account.email, account.org.takeIf { twice }).joinToString(" · ")
    return when (account.state) {
        "in" -> who.ifEmpty { "Signed in" }
        "lost" -> listOf("Signed out", who).filter { it.isNotEmpty() }.joinToString(" · ")
        else -> if (account.install) "Not installed on this Mac" else "Not signed in"
    }
}

// The usage of a sign-in's account: "claude:alt" is "alt" there, "codex" is "codex".
fun usageOf(usage: List<UsageAccount>?, id: String): UsageAccount? =
    usage?.firstOrNull { it.account == id.removePrefix("claude:") }

// Empty until the accounts are read.
fun signedInText(accounts: List<ClaudeAccount>?, providers: List<ProviderOption>): String {
    if (accounts == null) return ""
    val n = accounts.count { it.state == "in" } + providers.count { it.id == "codex" && it.enabled }
    return if (n == 0) "Not signed in" else "$n signed in"
}

// The sign-in to GitHub, by its id on the server.
const val GITHUB = "github"

fun signInName(accounts: ClaudeAccounts?, signing: Signing): String = when {
    signing.id == "codex" -> "ChatGPT"
    signing.id == GITHUB -> "GitHub"
    else -> (signing.step as? Step.Paste)?.slot
        ?: accounts?.accounts?.firstOrNull { it.id == signing.id }?.slot
        ?: "Claude"
}

private const val CODE_LIMIT = 4096

// What the sign-in page gives is one word; a link or a sentence on the clipboard is something else and is not sent.
fun isCode(text: String): Boolean {
    val code = text.trim()
    return code.length in 1..CODE_LIMIT && "://" !in code && code.none { it.isWhitespace() }
}

// slot: the Claude account it signs in, such as Work. toString leaves the link and the code out, as in Step.Type.
@Serializable
data class SignIn(
    val state: String = "",
    val paste: Boolean = false,
    val url: String? = null,
    val userCode: String? = null,
    val error: String? = null,
    val slot: String? = null,
    val expects: String? = null,
    val email: String? = null,
    val warns: String? = null,
    val detail: String? = null,
    val again: String? = null,
    val note: String? = null,
    val docs: String? = null
) {
    override fun toString() = "SignIn($state)"
}

// A row whose kind this app does not know has no button.
private val KINDS = setOf("signin", "terminal", "post", "connectors", "page", "recheck")

val SetupRow.button get() = action?.takeIf { it.kind in KINDS }

private const val EVERY_MS = 60_000L

fun shownSetup(rows: List<SetupRow>) = rows.filter { it.state != "ok" }

fun setupDue(last: Long, now: Long) = now - last >= EVERY_MS

sealed interface Step {
    data object Starting : Step

    // The page shows a code to paste here.
    data class Paste(val url: String, val slot: String? = null, val expects: String? = null) : Step {
        override fun toString() = "Paste"
    }

    // The page asks for this code. note: what helps when it refuses.
    data class Type(val url: String, val code: String, val note: String? = null) : Step {
        override fun toString() = "Type"
    }

    // The provider's program is not on the Mac; docs is its page about it.
    data class Missing(val why: String, val install: String, val docs: String?) : Step
    data object Installing : Step
    data object Checking : Step

    // Who is signed in now, and what is wrong with that.
    data class Done(val email: String? = null, val warns: String? = null) : Step {
        override fun toString() = "Done"
    }

    // A sentence, the label of the button that starts over, and the command's own line.
    data class Failed(val why: String, val again: String = "Retry", val detail: String? = null) : Step
}

// It ends on its own, so it is asked again and again.
val Step.follows get() = this is Step.Installing || this is Step.Type

val Step.page
    get() = when (this) {
        is Step.Paste -> url
        is Step.Type -> url
        else -> null
    }

fun failure(e: Throwable) = loadErrorText(e.message?.ifEmpty { null } ?: "Request failed")

fun started(reply: Result<SignIn>): Step {
    val s = reply.getOrElse { return Step.Failed(failure(it)) }
    return when (s.state) {
        "done" -> Step.Done(s.email, s.warns)
        "installing" -> Step.Installing
        "missing" -> Step.Missing(s.error.orEmpty(), s.again ?: "Install", s.docs)
        "waiting" -> waiting(s) ?: failed(s, "The sign-in page did not come")
        else -> failed(s, "Signing in did not work")
    }
}

private fun failed(s: SignIn, why: String) = Step.Failed(s.error ?: why, s.again ?: "Retry", s.detail)

private fun waiting(s: SignIn): Step? {
    val url = s.url?.takeIf { it.startsWith("https://") } ?: return null
    return if (s.paste) Step.Paste(url, s.slot, s.expects) else s.userCode?.let { Step.Type(url, it, s.note) }
}

// What a look at a sign-in changes. Null keeps the step: it is where it was, or the server did not answer.
fun looked(now: Step, reply: Result<SignIn>): Step? {
    val error = reply.exceptionOrNull()
    return when {
        error != null ->
            Step.Failed("Mekk was restarted, so this sign-in is over")
                .takeIf { (error as? ApiError)?.code == HTTP_NOT_FOUND }
        // Installed, and its page does not have a link yet.
        reply.getOrNull()?.let { it.state == "waiting" && it.url == null } == true -> null
        else -> started(reply).takeIf { it != now }
    }
}

private const val HTTP_NOT_FOUND = 404
