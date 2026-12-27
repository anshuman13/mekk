package no.pradhan.agentview.nativeapp.chat.buildpage

import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.chat.running.workTime
import no.pradhan.agentview.nativeapp.net.BuildPart
import no.pradhan.agentview.nativeapp.net.BuildStep
import no.pradhan.agentview.nativeapp.net.BuildTask
import no.pradhan.agentview.nativeapp.net.BuildTry
import no.pradhan.agentview.nativeapp.net.EngineBuild

// The plan, build and review of a feature that has its own file. The desktop has the same in feature/rules.rs.

internal const val PLANNED = "Plan"
private const val BUILD = "Build"

// A step on the feature's page. under: how much of it there is, such as "2 of 3 tasks". Its row has the place 0 before
// it starts.
data class StepRow(val row: WorkRow, val under: String)

// The tasks a task comes after.
fun rowsBefore(b: EngineBuild, n: Int, asks: Set<Int>): List<WorkRow> {
    val after = b.tasks.firstOrNull { it.n == n }?.after.orEmpty()
    return b.tasks.filter { it.n in after }.map { taskRow(b, it, asks) }
}

// The checks and reviews of a feature.
fun stepsOf(b: EngineBuild, part: BuildPart): List<BuildStep> =
    b.steps.filter { it.feature == part.id && it.kind in setOf("check", "review") }

// The feature whose plan this is.
fun plannedAt(b: EngineBuild, n: Int): BuildPart? = b.steps.firstOrNull { it.n == n && it.kind == PLAN }
    ?.let { s -> b.parts.firstOrNull { it.id == s.feature } }

private fun firstOf(b: EngineBuild, part: BuildPart) = tasksOf(b, part).firstOrNull { it.fix == null }

// The feature whose Build page this task has: the one that builds it whole, or its first group.
fun wholeAt(b: EngineBuild, n: Int): BuildPart? =
    b.parts.firstOrNull { it.whole && n in it.tasks }?.takeIf { firstOf(b, it)?.n == n }

// The step whose page has the row of this one: a fix is on that of the review, and the other groups and what you added
// later on the build's.
fun stepOver(b: EngineBuild, n: Int): Pair<Int, String>? {
    val task = b.taskAt(n) ?: return null
    val part = b.parts.firstOrNull { it.whole && n in it.tasks }
    return when {
        part == null || wholeAt(b, n) != null -> null
        task.fix != null -> stepsOf(b, part).lastOrNull()?.let { it.n to REVIEW }
        else -> firstOf(b, part)?.let { it.n to BUILD }
    }
}

// One that has not run. After the end of the build it does not come anymore.
private fun unstarted(b: EngineBuild, part: BuildPart, name: String): WorkRow {
    val gone = part.notBuilt?.takeIf { it.out }?.let(::missingWord) ?: "Not run".takeIf { b.state in ENDED }
    return WorkRow(0, name, if (gone != null) Mark.NotBuilt else Mark.Waiting, gone)
}

internal fun planRow(b: EngineBuild, part: BuildPart, asks: Set<Int>): StepRow {
    val step = b.steps.lastOrNull { it.kind == PLAN && it.feature == part.id }
    val sketches = b.screens.count { it.id in part.screens && it.drawing != null }
    return StepRow(
        step?.let { stepRow(b, it, it.n in asks, PLANNED) } ?: unstarted(b, part, PLANNED),
        if (sketches == 0) "" else plural(sketches, "sketch", "sketches")
    )
}

// The first task that is not done says how the build of a feature is.
internal fun builtRow(b: EngineBuild, part: BuildPart, asks: Set<Int>): StepRow {
    val own = tasksOf(b, part).filter { it.fix?.task == null }
    val rows = own.map { t ->
        val row = taskRow(b, t, asks)
        val going = row.mark == Mark.Working || row.mark == Mark.Waiting
        if (going && t.fix != null && t.notBuilt == null) row.copy(word = fixWord(t.state)) else row
    }
    val row = rows.firstOrNull { it.mark != Mark.Done } ?: rows.firstOrNull()
    val first = firstOf(b, part)?.n
    val pieces = own.filter { it.fix == null }.flatMap { t ->
        t.subtasks.map { it.done }.ifEmpty { listOf(t.state == "done") }
    }
    val done = pieces.count { it }
    return StepRow(
        if (row == null || first == null) unstarted(b, part, BUILD) else row.copy(n = first, name = BUILD),
        when {
            pieces.size < 2 -> ""
            done == pieces.size -> plural(done, "task")
            else -> "$done of ${pieces.size} tasks"
        }
    )
}

fun stepRows(b: EngineBuild, part: BuildPart, asks: Set<Int>): List<StepRow> = listOfNotNull(
    if (part.design) planRow(b, part, asks) else null,
    builtRow(b, part, asks),
    StepRow(reviewRow(b, part, asks) ?: unstarted(b, part, REVIEW), "")
)

// The groups of a feature's tasks, each with how far it is. None when one agent builds them all.
fun groupRows(b: EngineBuild, part: BuildPart, asks: Set<Int>): List<Pair<BuildTask, WorkRow>> =
    tasksOf(b, part).filter { it.group != null }.map { it to taskRow(b, it, asks) }

// What the review sent back to the build, or what you added to it later.
fun laterRows(b: EngineBuild, part: BuildPart, asks: Set<Int>, fixes: Boolean): List<WorkRow> {
    val first = firstOf(b, part)?.n
    val later = tasksOf(b, part).filter { it.fix?.task == null && it.group == null && it.n != first }
    return later.filter { (it.fix != null) == fixes }.map { taskRow(b, it, asks) }
}

// What the reviews of a feature fixed themselves.
fun fixedIn(b: EngineBuild, part: BuildPart): List<String> = stepsOf(b, part).flatMap { it.fixed }

// How long the agents of a step worked, over all their sessions.
fun worked(tries: List<BuildTry>, now: Long): String {
    val all = tries.sumOf { (it.end ?: now) - it.start }
    return when {
        all == 0L -> ""
        tries.any { it.end == null } -> "Working for ${workTime(all)}"
        else -> "Took ${workTime(all)}"
    }
}

fun statusOf(row: WorkRow, done: String = "Done"): String = row.word ?: when (row.mark) {
    Mark.Waiting -> "Waiting"
    Mark.Working -> "Building"
    Mark.Planning -> "Planning"
    Mark.NeedsYou -> "Needs you"
    Mark.NotBuilt -> "Not built"
    Mark.Done -> done
}
