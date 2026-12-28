package no.pradhan.agentview.nativeapp.codex.wiki

import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.codex.CodexStore
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.pageTitle
import no.pradhan.agentview.nativeapp.codex.toJson

// Deciding proposed claims.
class Change(val row: Row, val patch: Map<String, Any?>, val undo: Map<String, Any?>)

private fun pageOf(pages: List<Row>, fact: Row) = pages.firstOrNull {
    it.id == fact.str("page_id") && it.profile == fact.profile
}

// Checked by shared/fixtures/replace-target.json: the current claim at the
// end of id's superseded_by chain.
fun replaceTarget(facts: List<Row>, id: String, profile: String): Row? {
    fun alive(at: String) = facts.firstOrNull {
        it.id == at && it.profile == profile
    }?.takeIf { !it.deleted && (it.str("state") ?: "live") == "live" }
    val seen = HashSet<String>()
    var f = alive(id)
    while (f != null && seen.add(f.id)) {
        f = f.str("superseded_by")?.ifEmpty { null }?.let { alive(it) } ?: return f
    }
    return null
}

fun replacedClaim(
    fact: Row,
    facts: List<Row>,
    replaces: String? = fact.str(
        "replaces"
    )
) = replaces?.let { replaceTarget(facts, it, fact.profile) }

// A decided claim records when and, for a rejection, why; Undo clears both.
private val UNDECIDED = mapOf("state" to "proposed", "decided_at" to null, "reject_reason" to null)
private fun decided(state: String, at: Long, reason: String? = null) = mapOf(
    "state" to state,
    "decided_at" to at,
    "reject_reason" to reason
)

fun approveChanges(
    fact: Row,
    pages: List<Row>,
    facts: List<Row>,
    replaces: String? = fact.str(
        "replaces"
    ),
    at: Long = System.currentTimeMillis()
): List<Change> {
    val page = pageOf(pages, fact)?.takeIf { it.str("state") == "proposed" }
    val old = replacedClaim(fact, facts, replaces)
    // A pinned memory stays pinned in its new words.
    val pin = old?.long("pinned")?.takeIf { it > 0 }
    val approved = Change(fact, decided("live", at), UNDECIDED)
    return listOfNotNull(
        if (pin == null) {
            approved
        } else {
            Change(fact, approved.patch + ("pinned" to pin), approved.undo + ("pinned" to null))
        },
        page?.let { Change(it, mapOf("state" to "live"), mapOf("state" to "proposed")) },
        old?.let { Change(it, mapOf("superseded_by" to fact.id), mapOf("superseded_by" to null)) },
    )
}

fun replaceChanges(fact: Row, old: Row, pages: List<Row>, facts: List<Row>, at: Long = System.currentTimeMillis()) =
    listOf(Change(fact, decided("live", at) + ("replaces" to old.id), UNDECIDED + ("replaces" to null))) +
        approveChanges(fact, pages, facts, old.id, at).drop(1)

fun approveAllChanges(
    list: List<Row>,
    pages: List<Row>,
    facts: List<Row>,
    at: Long = System.currentTimeMillis()
): List<Change> {
    val seen = HashSet<String>()
    var now = facts
    return list.flatMap { fact ->
        val changes = approveChanges(fact, pages, now, at = at)
        now = now.map { r ->
            changes.firstOrNull {
                it.row.table == "facts" && it.row.key == r.key
            }?.let { c -> r.copy(f = r.f + c.patch.mapValues { toJson(it.value) }) } ?: r
        }
        changes.filter { it.row.table != "pages" || seen.add(it.row.key) }
    }
}

fun rejectChanges(
    list: List<Row>,
    pages: List<Row>,
    facts: List<Row>,
    reason: String? = null,
    at: Long = System.currentTimeMillis()
): List<Change> {
    val keys = list.map { it.key }.toSet()
    val left = proposals(facts).filter { it.key !in keys }.map { "${it.profile}:${it.str("page_id")}" }.toSet()
    val hit = list.map { "${it.profile}:${it.str("page_id")}" }.toSet()
    val gone = pages.filter { !it.deleted && it.str("state") == "proposed" && it.key in hit && it.key !in left }
    return list.map {
        Change(it, decided("rejected", at, reason), UNDECIDED)
    } + gone.map { Change(it, mapOf("state" to "rejected"), mapOf("state" to "proposed")) }
}

private val CHAT_ADDED_BY = Regex("^(?:claude|openrouter|codex):(.+)$")

// The chat a claim was proposed from, by id.
fun chatOf(f: Row): String? = f.str("added_by")?.let { CHAT_ADDED_BY.find(it)?.groupValues?.get(1) }

data class ProposalSource(val key: String, val label: String)

private val NAMED_SOURCES = mapOf(
    "corrections" to "Draft edits",
    "voice" to "Your voice",
    "people" to "People",
    "you" to "You"
)

// Where a proposed claim came from, checked by shared/fixtures/proposal-source.json; shared/build/proposalSource.ts
// says the same.
fun proposalSource(id: String, addedBy: String?): ProposalSource? {
    if (id.startsWith("learn:") || id.startsWith("said:")) return ProposalSource("chat", "Chat learning")
    if (id.startsWith("upd:")) return ProposalSource("update", "Decision update")
    val by = addedBy ?: ""
    return when {
        by.isEmpty() -> null
        by.startsWith("faq:") -> ProposalSource(by, "Slack FAQ")
        by in NAMED_SOURCES -> ProposalSource(by, NAMED_SOURCES.getValue(by))
        by.startsWith("slack:") -> ProposalSource("slack", "Slack")
        by.startsWith("pr:") -> ProposalSource("pr", "Pull request")
        else -> ProposalSource("agent", "Agent proposal")
    }
}

// What No says, and the reason it is kept under.
val NO_REASONS = listOf(
    "It is not true" to "Wrong",
    "Not worth keeping" to "Not useful",
    "It is already there" to "Already known",
    "Too narrow" to "Too narrow",
    "No reason" to null
)

class ReviewSection(val key: String, val title: String, val claims: List<Row>)

// The section of the claims whose page is gone.
private const val GONE = "gone"

// What waits for a yes by page, newest first and that of a page that is gone last, checked by
// shared/fixtures/review-batch.json.
fun reviewList(pages: List<Row>, facts: List<Row>): List<ReviewSection> {
    val alive = pages.filter { !it.deleted }.associateBy { it.key }
    return reviewProposals(facts)
        .groupBy { f -> f.str("page_id")?.ifEmpty { null }?.let { alive["${f.profile}:$it"] } }
        .map { (page, claims) ->
            if (page == null) {
                ReviewSection(GONE, "Page not found", claims)
            } else {
                ReviewSection(page.key, reviewTitle(page), claims)
            }
        }
        .sortedBy { it.key == GONE }
}

private fun reviewTitle(p: Row) = pageTitle(p) + if (p.str("state") == "proposed") " (new page)" else ""

// What waits on the Review page, for its row on the Library index; null when nothing does.
class ReviewOps(
    private val store: CodexStore,
    private val snack: (String, (() -> Unit)?) -> Unit,
    private val word: String = "claim",
    private val words: String = word + "s"
) {
    private fun run(changes: List<Change>, text: String) = write(changes)?.let { snack(text, it) } ?: Unit

    // What takes the changes back, or null when nothing was written.
    private fun write(changes: List<Change>): (() -> Unit)? {
        var any = false
        for (c in changes) any = store.update(c.row, c.patch) || any
        return if (any) ({ changes.reversed().forEach { store.update(it.row, it.undo) } }) else null
    }

    // Decides on one without a line at the foot, for a page that says it in its place. text is other words for it.
    fun answer(fact: Row, yes: Boolean, reason: String? = null, text: String? = null): (() -> Unit)? {
        val s = store.state.value
        return if (yes) {
            write(withText(approveAllChanges(listOf(fact), s.pages, s.facts), fact, text))
        } else {
            write(rejectChanges(listOf(fact), s.pages, s.facts, reason))
        }
    }

    // The approval of a fact, with other words for it when they were changed.
    private fun withText(changes: List<Change>, fact: Row, text: String?): List<Change> {
        val next = editedClaimText(fact.str("text"), text.orEmpty()) ?: return changes
        val first = changes.first()
        val old = mapOf("text" to fact.str("text"))
        return listOf(Change(first.row, first.patch + ("text" to next), first.undo + old)) + changes.drop(1)
    }

    fun replaceOne(fact: Row, old: Row): (() -> Unit)? {
        val s = store.state.value
        return write(replaceChanges(fact, old, s.pages, s.facts))
    }

    private fun noun(n: Int) = plural(n, word, words)
    fun approve(list: List<Row>) {
        val s = store.state.value
        run(
            approveAllChanges(list, s.pages, s.facts),
            "Approved ${noun(list.size)}"
        )
    }
    fun replace(fact: Row, old: Row) {
        val s = store.state.value
        run(
            replaceChanges(fact, old, s.pages, s.facts),
            "Approved 1 $word, replacing the old one"
        )
    }
    fun edit(fact: Row, text: String) {
        val next = editedClaimText(fact.str("text"), text) ?: return
        run(
            listOf(Change(fact, mapOf("text" to next), mapOf("text" to fact.str("text")))),
            "${word.replaceFirstChar(Char::uppercase)} updated"
        )
    }
    fun reject(list: List<Row>, reason: String? = null) {
        val s = store.state.value
        run(
            rejectChanges(list, s.pages, s.facts, reason),
            "Rejected ${noun(list.size)}"
        )
    }
}
