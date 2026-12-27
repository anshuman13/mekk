package no.pradhan.agentview.nativeapp.chat.account

import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.localDay
import no.pradhan.agentview.nativeapp.net.AccountName
import no.pradhan.agentview.nativeapp.net.AccountWaits
import no.pradhan.agentview.nativeapp.net.OnAccount
import java.time.format.DateTimeFormatter
import java.util.Locale

// What a chat says about the account it uses. The desktop has the same in chat/account.rs, and both run
// shared/fixtures/account-line.json.

private const val WEEKDAYS = 6L

// Null for today, else the weekday within six days and the date after that. As dayOf in shared/account.ts.
private fun dayOf(until: Long, now: Long): String? {
    val form = when (daysFrom(until, now)) {
        in Long.MIN_VALUE..0 -> return null
        in 1..WEEKDAYS -> "EEEE"
        else -> "d MMMM"
    }
    return DateTimeFormatter.ofPattern(form, Locale.ENGLISH).format(localDay(until))
}

internal fun untilTime(until: Long, now: Long) = listOfNotNull(dayOf(until, now), clock(until)).joinToString(" ")

internal fun atTime(until: Long, now: Long) = dayOf(until, now)?.let { "on $it " }.orEmpty() + "at ${clock(until)}"

// What the button of the line does.
sealed interface Does {
    val to: AccountName
    val label: String

    // Opens the question.
    data class Ask(override val to: AccountName) : Does {
        override val label get() = "Go on with ${to.name}"
    }

    data class Back(override val to: AccountName) : Does {
        override val label get() = "Go back to ${to.name}"
    }

    data class Retry(override val to: AccountName) : Does {
        override val label get() = "Retry"
    }

    data class SignIn(override val to: AccountName) : Does {
        override val label get() = "Sign in"
    }
}

data class AccountLine(val text: String, val warns: Boolean, val does: Does?)

// begins: the chat has no answer yet, or it is the page of a new one.
fun accountLine(on: OnAccount, begins: Boolean, now: Long): AccountLine? = when {
    on.waits != null -> AccountLine(waitsText(on, on.waits, begins, now), true, wayOut(on, on.waits))
    !on.moved -> null
    on.failed != null ->
        AccountLine("Still on ${on.used.name}. ${on.own.name} did not start.", true, Does.Retry(on.own))
    on.back -> AccountLine("${on.own.name} is back. This chat still uses ${on.used.name}.", false, Does.Back(on.own))
    on.told -> null
    else -> AccountLine("This chat uses ${on.used.name}.", false, Does.Back(on.own))
}

private fun wayOut(on: OnAccount, waits: AccountWaits) = when {
    on.moved -> Does.Back(on.own)
    waits.signedOut -> Does.SignIn(on.used)
    else -> on.other?.let(Does::Ask)
}

private fun waitsText(on: OnAccount, waits: AccountWaits, begins: Boolean, now: Long): String {
    val name = on.used.name
    val until = waits.until
    return when {
        waits.signedOut && begins -> "$name is signed out. This chat starts when you are signed in."
        waits.signedOut -> "$name is signed out. This chat waits."
        begins && until != null && on.bothFull ->
            "Both accounts are full until ${untilTime(until, now)}. Mordin reads this then."
        begins && until != null -> "$name is full. This chat starts ${atTime(until, now)}."
        begins -> "$name is full. This chat starts when it has room."
        until != null -> "$name is full until ${untilTime(until, now)}. This chat goes on by itself then."
        else -> "$name is full. This chat goes on by itself when it has room."
    }
}

// Under a message that waits.
fun goesText(on: OnAccount, now: Long): String? = on.waits?.let {
    when {
        it.signedOut -> "Goes when you are signed in"
        it.until != null -> "Goes ${atTime(it.until, now)}"
        else -> "Goes when ${on.used.name} has room"
    }
}

// In a list of chats.
fun listedText(waits: AccountWaits, now: Long) = when {
    waits.signedOut -> "Waits for sign in"
    waits.until != null -> "Waits until ${untilTime(waits.until, now)}"
    else -> "Waits for room"
}

// The title and the text.
fun moveQuestion(to: AccountName, own: String): Pair<String, String> {
    val whose = when (to.id) {
        "main" -> "your personal account"
        "alt" -> "your work account"
        else -> "the account ${to.name}"
    }
    return "Go on with ${to.name}?" to "Everything in this chat goes to $whose until you go back to $own."
}
