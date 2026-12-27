package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.pulls.doPull
import no.pradhan.agentview.nativeapp.app.hub.pulls.keepPull
import no.pradhan.agentview.nativeapp.app.hub.pulls.pullDetail
import no.pradhan.agentview.nativeapp.app.hub.pulls.pullHead
import no.pradhan.agentview.nativeapp.app.hub.submit
import no.pradhan.agentview.nativeapp.net.Finding
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.ui.loadErrorText
import no.pradhan.agentview.nativeapp.workspace.PrFile
import no.pradhan.agentview.nativeapp.workspace.findingKey
import no.pradhan.agentview.nativeapp.workspace.reviewPrPrompt
import no.pradhan.agentview.nativeapp.workspace.splitDiff
import java.util.UUID

// What the server says while the chat reads it.
internal const val READING = "Reading"

// One version of a pull request, with the patch of each file that has one.
class PullVersion(val d: PullRequestDetail, private val patches: Map<String, String>) {
    fun file(path: String) = d.files.firstOrNull { it.path == path }
    fun patch(path: String) = patches[path].orEmpty()
}

// The page of the pull request, or one behind it. A place is kept by its name.
sealed class PullView(val name: String) {
    data object Top : PullView("")
    data object Review : PullView("review")
    data class File(val path: String) : PullView(FILE + path)

    companion object {
        private const val FILE = "file "
        fun of(name: String?): PullView = when {
            name == null -> Top
            name.startsWith(FILE) -> File(name.removePrefix(FILE))
            name == Review.name -> Review
            else -> Top
        }
    }
}

// What the page keeps of the open pull request, how it goes from one of its pages to the next, and what it writes to
// your review. The server keeps the review and answers each write with all of it. A newer version waits while you read
// a file, until you ask for it or leave the file.
@Stable
class PullReading(internal val hub: Hub, val number: Int, private val places: MutableState<List<String>>) {
    var shown by mutableStateOf<PullVersion?>(null)
        private set
    var review by mutableStateOf(PullReview())
        private set
    private var coming by mutableStateOf<PullVersion?>(null)

    // There are commits that do not show yet, or that you have not gone on to.
    val newer get() = review.newer?.text ?: "There are newer commits".takeIf { coming != null }

    val view get() = PullView.of(places.value.lastOrNull())
    val open get() = shown?.d?.state.let { it == "" || it == "OPEN" }
    val sha get() = shown?.d?.sha.orEmpty()

    // Something goes to GitHub, or a chat is made.
    var sending by mutableStateOf(false)
        private set
    var making by mutableStateOf("")
        internal set

    // Where it went, once you merged it here.
    var merged by mutableStateOf<ActedPull?>(null)

    // Why the last press did nothing.
    var refused by mutableStateOf<String?>(null)

    // The commit the question before Approve is about, while it is open. A newer one does not change it.
    var asks by mutableStateOf<String?>(null)
    var writing by mutableStateOf<WriteOn?>(null)

    // What the button of your review sends.
    var says by mutableStateOf(PullEvent.APPROVE)

    // The text of your review, and what the server has of it.
    var text by mutableStateOf("")
    private var saved = ""

    // What was typed in the comments that are not added, by what they are on.
    private val kept = mutableMapOf<String, String>()
    private val lists = mutableMapOf<String, LazyListState>()

    // The line a comment stands on, for the file that opens next.
    var jump: Pair<PullSide, Int>? = null

    // The number of the last write, and of the newest answer.
    private var wrote = 0
    private var heard = 0

    // The next version leads to the first file that is not read.
    private var thenRead = false
    var reload: () -> Unit = {}

    suspend fun load() {
        val before = wrote
        val d = hub.pullDetail(number)
        got(PullVersion(d, withContext(Dispatchers.Default) { splitDiff(d.diff) }), before)
    }

    fun got(new: PullVersion, before: Int = wrote) {
        // The answer of a write that was sent since knows more than this.
        if (wrote == before) took(new.d.review)
        val other = shown.let { it != null && it.d.sha != new.d.sha }
        // What you read stays as it is until you ask for the new commits.
        if (other && !thenRead) {
            coming = new
            return
        }
        coming = null
        shown = new
        if (thenRead) {
            thenRead = false
            unread()?.let { go(PullView.File(it.path)) }
        }
    }

    private fun took(r: PullReview) {
        if (text == saved && saved != r.text) {
            text = r.text
            saved = r.text
        }
        review = r
    }

    private val newest get() = (coming ?: shown)?.d?.sha

    // Looks for new commits, for what you did on the Mac, and for the answer of the chat that reads it.
    suspend fun look() {
        val head = attempt { hub.pullHead(number) }.getOrNull()
        val news = head != null && (head.sha != newest || head.changed > review.changed)
        if (news || review.rows.agent?.text == READING) reload()
    }

    // `done` gets why it did not go through, or null.
    private fun write(act: String, body: String, done: (String?) -> Unit = {}) {
        val nth = ++wrote
        hub.keepPull(number, act, body) { got ->
            got.onSuccess { r ->
                if (nth > heard) took(r)
                heard = maxOf(heard, nth)
                if (newest != null && r.sha != newest) reload()
            }
            done(got.exceptionOrNull()?.let { loadErrorText(it.message.orEmpty()).ifEmpty { "It did not go through" } })
        }
    }

    fun go(to: PullView) {
        val from = view
        if (from == to) return
        leave()
        places.value = when {
            to == PullView.Top -> emptyList()
            // One file comes in the place of the other, so Back leads to the page.
            to is PullView.File && from is PullView.File -> places.value.dropLast(1) + to.name
            else -> places.value + to.name
        }
        if (to is PullView.File && !hub.readOnly) shown?.file(to.path)?.let { mark(it, "opened") }
    }

    fun back(): Boolean {
        if (places.value.isEmpty()) return false
        val left = places.value.dropLast(1)
        leave()
        places.value = left
        return true
    }

    private fun leave() {
        saveText()
        refused = null
        asks = null
    }

    fun list(path: String) = lists.getOrPut(path) { LazyListState() }

    fun isRead(f: PrFile) = f.path in review.read

    // Read, or opened when it is too long to show whole.
    private fun isDone(f: PrFile) = isRead(f) || (f.shown != null && f.path in review.opened)

    // The first file you have not read, after this one when it is given.
    fun unread(after: String? = null): PrFile? {
        val files = shown?.d?.files.orEmpty()
        return files.drop(files.indexOfFirst { it.path == after } + 1).firstOrNull { !isDone(it) }
    }

    // The next one you have not read, from its start, else your review, or the page of your own.
    fun next() {
        val to = unread((view as? PullView.File)?.path)
        to?.let { lists.remove(it.path) }
        val end = if (review.mine || !open) PullView.Top else PullView.Review
        go(to?.let { PullView.File(it.path) } ?: end)
    }

    // The first file you have not read, else the first.
    fun read() {
        (unread() ?: shown?.d?.files?.firstOrNull())?.let { go(PullView.File(it.path)) }
    }

    // Goes on with the commits that came while you read.
    fun readNew() = write("seen", shaBody(newest.orEmpty())) { why ->
        if (why == null) thenRead = true else refused = why
        // The changed files come first now.
        reload()
    }

    // One that was not kept leaves the file as it is, which is what you see.
    fun mark(f: PrFile, mark: String) = write("mark", markBody(f, mark, sha))

    // Its last line was on screen.
    fun ended(path: String) {
        val f = shown?.file(path) ?: return
        if (f.shown == null && !isRead(f) && !hub.readOnly) mark(f, "read")
    }

    fun typed(on: WriteOn) = kept[on.key] ?: (on as? WriteOn.Change)?.comment?.text.orEmpty()

    fun type(on: WriteOn, text: String) {
        kept[on.key] = text
    }

    // Keeps the comment on the server until the review goes out.
    fun add(on: WriteOn, text: String) = write("comment", commentBody(on, text.trim(), sha, newId())) { why ->
        if (why == null) kept.remove(on.key) else refused = "${why.trimEnd('.')}. Your text is kept."
    }

    fun remove(c: PullComment) {
        kept.remove(c.id)
        write("uncomment", idBody(c.id)) { refused = it }
    }

    // A finding as a comment, with its line when that is in the change.
    fun keep(f: Finding, quote: String?, done: (Boolean) -> Unit) =
        write("comment", findingComment(f, findingKey(f), quote, sha, newId())) { why ->
            refused = why
            done(why == null)
        }

    // Your text goes to the server when it is another one than it has, so the Mac has it too.
    fun saveText() {
        // What is being sent goes with the review.
        if (text == saved || sending || hub.readOnly) return
        val before = saved
        saved = text
        write("text", textBody(text, sha)) { why -> if (why != null) saved = before }
    }

    fun approve() {
        if (review.approve != null) asks = sha else send(PullEvent.APPROVE)
    }

    // What does not get through stays, and Your review says why.
    fun send(event: PullEvent, sha: String = this.sha) {
        if (sending) return
        sending = true
        refused = null
        write("send", sendBody(event, text, sha)) { why ->
            sending = false
            when {
                // There may be commits you have not read.
                why != null -> refused = why
                review.failed != null -> go(PullView.Review)
                else -> {
                    text = review.text
                    saved = text
                    go(PullView.Top)
                    onSent()
                }
            }
            if (why != null || review.failed == null) reload()
        }
    }

    // The review went out, so the list says something else now.
    var onSent: () -> Unit = {}

    // The page stays, and its row says that the agent reads.
    fun askAgent() {
        if (hub.writes.allowed()) {
            hub.submit(reviewPrPrompt(number), false, chat = hub.pageChat) { refused = "That did not reach the chat" }
            write("asked", "{}") { refused = it }
        }
    }

    // Something that goes to GitHub at once.
    internal fun send(act: String, body: String, done: () -> Unit = {}) {
        if (sending) return
        sending = true
        refused = null
        hub.doPull(number, act, body) { why ->
            sending = false
            refused = why
            if (why == null) done()
            reload()
        }
    }

    // An answer goes out now. What does not get there stays in the field.
    fun reply(on: WriteOn.Reply, text: String) = hub.doPull(
        number,
        "reply",
        replyBody(on.thread.id, text.trim())
    ) { why ->
        if (why == null) kept.remove(on.key) else refused = "${why.trimEnd('.')}. Your text is kept."
        reload()
    }
}

fun PullReading.toLine(path: String, side: PullSide, line: Int) {
    jump = side to line
    go(PullView.File(path))
}

private fun newId() = UUID.randomUUID().toString()
