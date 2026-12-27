package no.pradhan.agentview.nativeapp.finance.portfolio

import no.pradhan.agentview.nativeapp.finance.Txn
import no.pradhan.agentview.nativeapp.finance.dayText
import no.pradhan.agentview.nativeapp.finance.nokText

private val WORDS = mapOf(
    "deposit" to "paid in",
    "withdrawal" to "taken out",
    "tax" to "tax held back",
    "other" to "currency exchange"
)

// "18 Dec, bought 23 at 175,05".
internal fun txnLine(t: Txn, today: String): String {
    val what = when (t.type) {
        "buy" -> "bought ${qty(t.quantity)} at ${price(t.price)}"
        "sell" -> "sold ${qty(t.quantity)} at ${price(t.price)}"
        else -> WORDS[t.type] ?: t.type
    }
    return "${dayText(t.date, today)}, $what"
}

// In kroner when its value is known.
internal fun txnAmount(t: Txn): String = when {
    t.currency == "NOK" -> nokText(t.amount)
    t.amountNok != null -> nokText(t.amountNok)
    else -> money(t.amount, t.currency)
}

private val OF_A_STOCK = setOf("buy", "sell", "dividend", "tax")

// The stock a transaction is about; a deposit or a fee has none.
internal fun stockOf(t: Txn): String? = t.symbol.takeIf { it.isNotEmpty() && t.type in OF_A_STOCK }
