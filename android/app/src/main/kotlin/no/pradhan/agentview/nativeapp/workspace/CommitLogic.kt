package no.pradhan.agentview.nativeapp.workspace

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.dayStart

// What Source Control's box says comes next, and which files go into a commit.
// shared: commit-step.json and commit-ticks.json, the desktop's `step.rs` and `ticks.rs`.

// shared/protocol.ts GitPush.
@Serializable
data class GitPush(
    val id: Long = 0,
    val state: String = "",
    val commits: Int = 0,
    val branch: String = "",
    // What was printed: the last line while it runs, the last ones once it failed.
    val line: String? = null,
    val tail: String? = null,
    // Others' commits that are in the way, and the first name when all are from one person.
    val theirs: Int? = null,
    val by: String? = null,
    // The stash entry with the changes that did not fit after the pull.
    val kept: String? = null,
    // What comes after it: `pr`, `open-pr`, `live`, `signin` or `chat`.
    val leads: String? = null,
    val pr: Int? = null,
    // `pr` is merged into `base`, which is the default branch otherwise.
    val merged: Boolean = false,
    val base: String? = null
)

@Serializable
data class UnpushedCommit(
    val hash: String = "",
    val subject: String = "",
    val at: Long = 0,
    val author: String = "",
    val mine: Boolean = false,
    val files: Int = 0
)

@Serializable
data class GitNext(
    // False in a folder without git.
    val git: Boolean = true,
    val remote: Boolean = false,
    val operation: String? = null,
    val unpushed: Int = 0,
    // The newest of them.
    val commits: List<UnpushedCommit> = emptyList(),
    val push: GitPush? = null
)

enum class StepDoes(val word: String) {
    INIT("init"),
    PUSH("push"),
    PULL_THEN_PUSH("pull-push"),
    STOP("stop"),

    // These three ask the chat.
    FIX("fix"),
    SOLVE("solve"),
    PUBLISH("publish"),
    FINISH("finish"),
    ABORT("abort"),

    // The form of a new pull request.
    OPEN_PR("open-pr"),

    // Shows the open pull request.
    PR("pr"),

    // Shows what can go to customers.
    LIVE("live"),

    // To GitHub.
    SIGN_IN("sign-in"),
    CHAT("chat")
}

// What stands under the box.
enum class StepShows { LINE, TAIL, COMMITS, TORN }

data class StepPress(val label: String, val does: StepDoes)

data class CommitStep(
    val title: String,
    val under: String? = null,
    val main: StepPress? = null,
    val second: StepPress? = null,
    val shows: StepShows? = null
)

private fun commits(n: Int) = "$n ${if (n == 1) "commit" else "commits"}"
private fun files(n: Int) = "$n ${if (n == 1) "file" else "files"}"
private fun notPushed(n: Int) = "${commits(n)} ${if (n == 1) "is" else "are"} not pushed"
private fun yours(n: Int) = if (n == 1) "Your commit is still" else "Your $n commits are still"

private val askFix = StepPress("Fix in a session", StepDoes.FIX)
private val pushAgain = StepPress("Push again", StepDoes.PUSH)
private val retry = StepPress("Retry", StepDoes.PUSH)

// The box, or none when there is only something to commit or nothing at all. `files` is how many are listed and `torn`
// how many of them are in conflict.
fun nextStep(next: GitNext, files: Int, torn: Int, mac: String): CommitStep? = when {
    !next.git -> CommitStep(
        "This folder is not in git",
        "With git you can read what changed, undo it and send it to GitHub.",
        StepPress("Start using git", StepDoes.INIT)
    )
    next.operation != null || torn > 0 -> clash(next, torn)
    else -> next.push?.let { pushing(it, mac) } ?: when {
        files > 0 -> null
        next.unpushed > 0 -> unsent(next, mac)
        else -> next.push?.let(::arrived)
    }
}

private val toChat = StepPress("Back to the session", StepDoes.CHAT)
private val seeLive = StepPress("See what can go live", StepDoes.LIVE)

// It is there, or they are.
private fun itIs(n: Int) = if (n == 1) "It is" else "They are"

// A button, and Back to the session beside it unless it is that one.
private fun leadsOn(title: String, under: String, press: StepPress?) =
    CommitStep(title, under, press ?: toChat, toChat.takeIf { press != null })

// What a push that went through leads on to.
private fun arrived(p: GitPush): CommitStep? = when {
    p.state != "done" -> null
    p.merged && p.pr != null -> mergedStep(p.pr, p.base ?: p.branch, p.leads == "live")
    else -> {
        val (under, press) = whereTo(p)
        leadsOn("${commits(p.commits)} ${if (p.commits == 1) "is" else "are"} on GitHub", under, press)
    }
}

private fun whereTo(p: GitPush): Pair<String, StepPress?> {
    val n = p.commits
    val on = "${itIs(n)} on ${if (p.branch == p.base) p.branch else "the branch ${p.branch}"}."
    return when (p.leads.takeIf { it != "pr" || p.pr != null }) {
        "pr" -> "${itIs(n)} in pull request #${p.pr}." to StepPress("Open the pull request", StepDoes.PR)
        "open-pr" -> on to StepPress("Open a pull request", StepDoes.OPEN_PR)
        "signin" -> "$on Sign in to GitHub to open a pull request." to StepPress("Sign in", StepDoes.SIGN_IN)
        "live" -> "$on Customers do not have ${if (n == 1) "it" else "them"} yet." to seeLive
        else -> on to null
    }
}

// After a merge into `base`. `live`: it can go to customers from there.
// removed: its branch is gone on GitHub. folder: Mekk removes its folder once the chat there is quiet.
fun mergedStep(
    number: Int,
    base: String,
    live: Boolean,
    removed: Boolean = false,
    folder: Boolean = false
) = leadsOn(
    "Pull request #$number is merged",
    "It is on $base" + (if (removed) " and its branch is removed." else ".") +
        (if (folder) " Its folder goes by itself." else "") +
        if (live) " Customers do not have it yet." else "",
    seeLive.takeIf { live }
)

private fun unsent(next: GitNext, mac: String): CommitStep {
    val n = next.unpushed
    if (next.remote) {
        return CommitStep(notPushed(n), main = StepPress("Push", StepDoes.PUSH), shows = StepShows.COMMITS)
    }
    return CommitStep(
        if (n == 1) "The first commit is made" else "${commits(n)} are only on $mac",
        "This folder is not on GitHub yet.",
        StepPress("Ask the session to put it there", StepDoes.PUBLISH)
    )
}

// Git's name for what it stopped in, and the button that goes on.
private fun operationWords(op: String): Pair<String, String> {
    val name = op.replaceFirstChar { it.uppercase() }
    return name to if (op == "merge") "Finish the merge" else "Continue $name"
}

// Git waits for conflicts to be solved, in the pull before a push, in an operation started elsewhere, or in none.
private fun clash(next: GitNext, torn: Int): CommitStep {
    val op = next.operation
    val pull = next.push?.takeIf { it.state == "conflict" }
    val back = when {
        op == null -> null
        pull != null -> StepPress("Take the pull back", StepDoes.ABORT)
        else -> StepPress("Abort", StepDoes.ABORT)
    }
    if (op != null && torn == 0) {
        val (name, finish) = operationWords(op)
        return CommitStep("$name stopped, all solved", main = StepPress(finish, StepDoes.FINISH), second = back)
    }
    val ask = "Ask the chat to solve ${if (torn == 1) "it" else "them"}"
    return CommitStep(
        clashTitle(op, pull, torn),
        pull?.let { "${whyTorn(it, torn)} Nothing was pushed." },
        StepPress(ask, StepDoes.SOLVE),
        back,
        StepShows.TORN
    )
}

private fun clashTitle(op: String?, pull: GitPush?, torn: Int): String {
    val one = torn == 1
    return when {
        pull != null -> "${files(torn)} ${if (one) "clashes" else "clash"} with what ${pull.by ?: "others"} pushed"
        op != null -> "${operationWords(op).first} stopped, ${files(torn)} left"
        else -> "${files(torn)} ${if (one) "has" else "have"} a conflict"
    }
}

private fun whyTorn(pull: GitPush, torn: Int): String {
    val what = if (torn == 1) "it" else "them"
    return when {
        pull.kept != null -> "Your own text is also in Kept copies."
        pull.by != null -> "Both of you changed $what."
        else -> "Both sides changed $what."
    }
}

// A push that runs or did not go through.
private fun pushing(p: GitPush, mac: String): CommitStep? {
    val yours = yours(p.commits)
    return when (p.state) {
        "running" -> CommitStep(
            "Pushing ${commits(p.commits)}",
            "You can leave this page.",
            second = StepPress("Stop", StepDoes.STOP),
            shows = StepShows.LINE
        )
        "check" ->
            CommitStep("Nothing was pushed", "A check failed. $yours here.", askFix, pushAgain, StepShows.TAIL)
        "refused" -> CommitStep("The push was refused", "$yours here.", askFix, pushAgain, StepShows.TAIL)
        "behind" -> CommitStep(
            "${p.by ?: "Others"} pushed first",
            when (p.theirs) {
                1 -> "Their commit comes"
                null, 0 -> "Their commits come"
                else -> "Their ${p.theirs} commits come"
            } + " in before yours can go out.",
            StepPress("Pull, then push", StepDoes.PULL_THEN_PUSH)
        )
        "offline" -> CommitStep("GitHub does not answer", "$yours on $mac.", retry)
        "signin" -> CommitStep(
            "Not signed in to GitHub",
            "$yours on $mac. Sign in to GitHub there, then try again.",
            retry,
            shows = StepShows.TAIL
        )
        else -> null
    }
}

// Whether the commit field shows, and whether its button is the filled one. PLAIN stands under another box.
enum class CommitField { HIDDEN, MAIN, PLAIN }

fun commitField(next: GitNext, files: Int, torn: Int, above: Boolean) = when {
    !next.git || next.operation != null || torn > 0 || files == 0 -> CommitField.HIDDEN
    above -> CommitField.PLAIN
    else -> CommitField.MAIN
}

// The quiet line while the filled button is Commit: the commits that are not pushed, or where a push has led.
data class AlsoStep(val title: String, val press: StepPress)

fun alsoStep(next: GitNext, field: CommitField): AlsoStep? = when {
    field != CommitField.MAIN || !next.remote -> null
    next.unpushed > 0 -> AlsoStep(notPushed(next.unpushed), StepPress("Push", StepDoes.PUSH))
    else -> next.push?.let(::arrived)?.let { s ->
        s.main?.takeIf { it.does != StepDoes.CHAT }?.let { AlsoStep(s.title, it) }
    }
}

// The line under a commit that is not pushed.
fun commitLine(c: UnpushedCommit, now: Long): String {
    val who = if (c.mine) "you" else c.author.substringBefore(' ')
    val at = if (dayStart(c.at) == dayStart(now)) "at ${clock(c.at)}" else "on ${dayIn(c.at, now)}"
    return listOfNotNull(files(c.files).takeIf { c.files > 0 }, "$who $at").joinToString(", ")
}

// What a button sends to the chat. `torn` are the files in conflict.
fun chatText(does: StepDoes, next: GitNext, torn: List<String>): String? {
    val push = next.push ?: GitPush()
    return when (does) {
        StepDoes.FIX -> {
            val (said, then) = if (push.state == "check") {
                "A check failed when I pushed, so nothing was pushed. It ended with:" to
                    "Find out why, fix it and commit the fix. Do not push."
            } else {
                "My push was refused. Git said:" to "Find out why and fix what you can. Do not push."
            }
            "$said\n\n```\n${push.tail.orEmpty()}\n```\n\n$then"
        }
        StepDoes.SOLVE -> solveText(push, next.operation, torn)
        StepDoes.PUBLISH ->
            "Put this folder on GitHub: make a private repository for it, add it as origin and push this branch."
        else -> null
    }
}

private fun solveText(push: GitPush, op: String?, torn: List<String>): String {
    val pull = push.state == "conflict"
    val whose = push.by ?: "others"
    val said = when {
        op == "merge" && pull -> "Pulling what $whose pushed stopped on conflicts in:"
        op != null -> "Git stopped in a $op, with conflicts in:"
        pull -> "My uncommitted changes clash with what $whose pushed in:"
        else -> "There are conflicts in:"
    }
    val then = when {
        op == "merge" && pull -> "stage the files and finish the merge. Do not push."
        op != null -> "stage the files and continue the $op. Do not push."
        pull -> "and stage the files. Do not commit or push, and leave the stash as it is."
        else -> "and stage the files. Do not commit or push."
    }
    return "$said\n\n${torn.joinToString("\n") { "- $it" }}\n\nSolve them so that both changes are kept, $then"
}

enum class Tick { ON, OFF, HALF }

// A changed file, once, with the state it has against the last commit. `half`: something of it is staged and something
// is not.
data class ChangeRow(val file: GitFile, val half: Boolean = false)

fun changeRows(files: List<GitFile>): List<ChangeRow> = files.groupBy { it.path }.values.map { both ->
    val index = both.firstOrNull { it.staged }
    val disk = both.firstOrNull { !it.staged }
    if (index == null || disk == null) return@map ChangeRow(both.first())
    val status = when {
        disk.status == "D" -> "D"
        index.status == "D" -> "M"
        else -> index.status
    }
    ChangeRow(index.copy(status = status, conflict = both.any { it.conflict }), half = true)
}

// Which files go into the next commit. A tick is only the app's until the commit; git's staging is read, not written.
// `chosen` is null until the first choice: then all go in, or only what was staged before.
@Serializable
data class Ticks(private val chosen: Chosen? = null) {
    // `rest` is what a file without a choice of its own gets, also one that changes later, and `flipped` have the other
    // value. `parts` go in as they are staged.
    @Serializable
    data class Chosen(
        val rest: Boolean,
        val flipped: Set<String> = emptySet(),
        val parts: Set<String> = emptySet()
    ) {
        fun of(row: ChangeRow): Tick {
            val path = row.file.path
            val on = when {
                path !in parts -> rest != (path in flipped)
                row.half -> return Tick.HALF
                else -> row.file.staged
            }
            return if (on) Tick.ON else Tick.OFF
        }
    }

    val untouched get() = chosen == null

    // `halted` is while git waits for conflicts: then a tick is git's own staging.
    private fun now(rows: List<ChangeRow>, halted: Boolean = false): Chosen {
        if (chosen != null && !halted) return chosen
        val (parts, whole) = rows.filter { it.file.staged }.partition { it.half }
        val paths = { some: List<ChangeRow> -> some.map { it.file.path }.toSet() }
        return Chosen(!halted && parts.isEmpty() && whole.isEmpty(), paths(whole), paths(parts))
    }

    fun all(rows: List<ChangeRow>, halted: Boolean = false): List<Tick> = now(rows, halted).let { c -> rows.map(c::of) }

    fun flip(path: String, rows: List<ChangeRow>): Ticks {
        val c = now(rows)
        val on = rows.any { it.file.path == path && c.of(it) == Tick.ON }
        return Ticks(c.copy(flipped = if (on == c.rest) c.flipped + path else c.flipped - path, parts = c.parts - path))
    }

    fun flipAll(rows: List<ChangeRow>) = Ticks(Chosen(rest = headingTick(all(rows)) != Tick.ON))

    // A part of the file was left out or put in, which git's staging then says.
    fun part(path: String, rows: List<ChangeRow>) = now(rows).let { Ticks(it.copy(parts = it.parts + path)) }
}

// The tick for all files.
fun headingTick(all: List<Tick>) = when {
    all.isNotEmpty() && all.all { it == Tick.ON } -> Tick.ON
    all.all { it == Tick.OFF } -> Tick.OFF
    else -> Tick.HALF
}

fun tickedCount(all: List<Tick>) = all.count { it != Tick.OFF }

// What a commit gets: the files that go in whole, and those that go in as they are staged.
data class Picked(val files: List<String>, val parts: List<String>)

fun picked(rows: List<ChangeRow>, all: List<Tick>): Picked {
    val of = { tick: Tick -> rows.zip(all).filter { it.second == tick }.map { it.first.file.path } }
    return Picked(of(Tick.ON), of(Tick.HALF))
}

// What a half tick means.
fun halfText(path: String, status: GitStatus): String {
    val p = status.parts[path]
    if (p == null || p.goes >= p.of) return "An older version goes in"
    return "${p.goes} of ${p.of} changes ${if (p.goes == 1) "goes" else "go"} in"
}

// The line on the page of the commit for files that do not go in whole.
fun halfLine(rows: List<ChangeRow>, all: List<Tick>, status: GitStatus): String? {
    val half = picked(rows, all).parts
    val path = half.singleOrNull() ?: return if (half.isEmpty()) null else "Only a part of ${half.size} files goes in"
    val name = path.substringAfterLast('/')
    val p = status.parts[path]?.takeIf { it.goes < it.of }
    return when (p?.goes) {
        null -> "An older version of $name goes in"
        1 -> "1 of ${p.of} changes in $name goes in"
        else -> "${p.goes} of ${p.of} changes in $name go in"
    }
}

// While the last commit is changed, which may be its message only. `outside` files go in too.
fun amendLabel(all: List<Tick>, outside: Int) = when (val n = tickedCount(all) + outside) {
    0 -> "Change the message"
    else -> "Change it and add ${files(n)}"
}

// What a row says of its file, with the lines it gained and lost where they are known.
fun rowEnd(f: GitFile, lines: PrFile?): String {
    if (f.conflict) return "Clash"
    val add = lines?.additions?.takeIf { it > 0 }?.let { "+$it" }
    val del = lines?.deletions?.takeIf { it > 0 }?.let { "\u2212$it" }
    val counts = listOfNotNull(add, del).joinToString(" ").ifEmpty { null }
    return listOfNotNull(stateWord(f), counts).joinToString(", ")
}

// Why not all files are ticked, before the user chose any.
fun pickedBefore(ticks: Ticks, all: List<Tick>, halted: Boolean): String? {
    if (halted || !ticks.untouched || headingTick(all) != Tick.HALF) return null
    val n = tickedCount(all)
    return if (n == 1) {
        "Only the file picked in a terminal or by the chat is ticked."
    } else {
        "Only the $n files picked in a terminal or by the chat are ticked."
    }
}
