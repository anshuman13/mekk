package no.pradhan.agentview.nativeapp.finance.portfolio

import no.pradhan.agentview.nativeapp.finance.Txn
import no.pradhan.agentview.nativeapp.finance.dayText
import no.pradhan.agentview.nativeapp.finance.signedKroner

// The filter of the currency exchanges. They are stored as "other", with a pair such as USD.NOK as their symbol.
internal const val EXCHANGE = "exchange"

private val PAIR = Regex("[A-Z]{3}\\.[A-Z]{3}")

internal fun isExchange(t: Txn): Boolean = t.type == "other" && PAIR.matches(t.symbol)

private fun capital(s: String) = s.replaceFirstChar { it.uppercase() }

internal fun kindName(kind: String): String = when (kind) {
    "buy" -> "Bought"
    "sell" -> "Sold"
    EXCHANGE -> "Currency exchange"
    else -> capital(kind)
}

// "Bought 23 Sunrise Solar", "Dividend from Mill Bank", "Deposit".
internal fun txnTitle(t: Txn): String {
    val name = t.name.ifEmpty { t.symbol }
    val n = qty(Math.abs(t.quantity))
    return when {
        t.type == "buy" || t.type == "sell" -> "${kindName(t.type)} $n $name"
        t.type == "dividend" && name.isNotEmpty() -> "Dividend from $name"
        isExchange(t) -> "Exchanged $name"
        else -> kindName(t.type)
    }
}

// "18 Dec · 175,05 USD".
internal fun txnLine(t: Txn, today: String): String {
    val about = when {
        (t.type == "buy" || t.type == "sell") && t.price > 0 -> money(t.price, t.currency)
        t.type == "buy" || t.type == "sell" || t.type == "dividend" || isExchange(t) -> ""
        else -> t.name
    }
    return listOf(dayText(t.date, today), about).filter { it.isNotEmpty() }.joinToString(" · ")
}

// In kroner when its value is known.
internal fun txnAmount(t: Txn): String = when {
    t.currency == "NOK" -> signedKroner(t.amount)
    t.amountNok != null -> signedKroner(t.amountNok)
    else -> money(t.amount, t.currency)
}

private val OF_A_STOCK = setOf("buy", "sell", "dividend", "tax")

// The stock a transaction is about; a deposit or a fee has none.
internal fun stockOf(t: Txn): String? = t.symbol.takeIf { it.isNotEmpty() && t.type in OF_A_STOCK }
