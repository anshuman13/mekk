package no.pradhan.agentview.nativeapp.finance

import io.github.anshuman13.tilework.TabItem

// Finance's tabs in order; the first is the default.
internal const val OVERVIEW = "overview"
internal const val PORTFOLIO = "portfolio"
internal const val MARKETS = "markets"
internal val FINANCE_TABS =
    listOf(TabItem(OVERVIEW, "Overview"), TabItem(PORTFOLIO, "Portfolio"), TabItem(MARKETS, "Markets"))

// The tab of a link's view. A link to a view that is part of a tab now opens that tab.
fun financeTab(view: String?): String? = when (view) {
    "personal" -> OVERVIEW
    "watchlist" -> MARKETS
    else -> view?.takeIf { v -> FINANCE_TABS.any { it.id == v } }
}

internal enum class FinanceArea { Money, Portfolio, Markets }

// The pages that open over the tabs. One that is mine holds amounts, so it is not there while they are hidden.
internal enum class FinancePage(
    val title: String,
    val area: FinanceArea,
    val mine: Boolean = area != FinanceArea.Markets
) {
    Home("Home", FinanceArea.Money),
    Cash("Cash", FinanceArea.Money),
    Pension("Pension", FinanceArea.Money),
    Budget("Budget", FinanceArea.Money),
    Income("Income", FinanceArea.Money),
    Transactions("Transactions", FinanceArea.Portfolio),
    Returns("Returns", FinanceArea.Portfolio),
    Allocation("Allocation", FinanceArea.Portfolio),
    Dividends("Dividends and fees", FinanceArea.Portfolio),
    Accounts("Accounts", FinanceArea.Portfolio, mine = false),
    Account("Account", FinanceArea.Portfolio),
    Statement("Upload a statement", FinanceArea.Portfolio, mine = false),
    Watchlist("Watchlist", FinanceArea.Markets),
    Indexes("Indexes", FinanceArea.Markets),
    Rates("Currencies and rates", FinanceArea.Markets),
    Companies("Biggest companies", FinanceArea.Markets),
    Movers("What moved", FinanceArea.Markets),
    Sectors("US sectors", FinanceArea.Markets);

    // Where Back goes; null is the tab.
    val up: FinancePage? get() = if (this == Account || this == Statement) Accounts else null

    // The name of the page or tab under it.
    val under: String
        get() = up?.title ?: when (area) {
            FinanceArea.Money -> "Finance"
            FinanceArea.Portfolio -> "Portfolio"
            FinanceArea.Markets -> "Markets"
        }
}

internal val PORTFOLIO_PAGES = listOf(
    FinancePage.Transactions,
    FinancePage.Returns,
    FinancePage.Allocation,
    FinancePage.Dividends,
    FinancePage.Accounts
)
