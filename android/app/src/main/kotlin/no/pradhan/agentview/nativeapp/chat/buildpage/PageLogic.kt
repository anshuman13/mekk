package no.pradhan.agentview.nativeapp.chat.buildpage

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.partOfScreen
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.partOfTask
import no.pradhan.agentview.nativeapp.chat.buildpage.plan.planTask
import no.pradhan.agentview.nativeapp.net.BuildPart
import no.pradhan.agentview.nativeapp.net.BuildPlan
import no.pradhan.agentview.nativeapp.net.ChatRun
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.net.PlanPart
import no.pradhan.agentview.nativeapp.net.SessionPlan
import no.pradhan.agentview.nativeapp.net.Subtask

// Which chats have the build page, what it shows and what its header says.

// run: the chat's newest build. One of the old loop keeps its own views until it is over and a newer plan is written.
fun hasBuildPage(plan: SessionPlan?, run: ChatRun?): Boolean = when {
    run == null -> plan != null
    run.engine -> true
    else -> plan != null && run.state == "done" && plan.at > (run.endedAt ?: run.startedAt)
}

// What fills the page. Each has its own file.
// Agent: the chat of a task's agent.
// Tried: what Open it tells, of the build or of the part.
enum class Body { Plan, Picture, Part, Task, Subtask, Agent, Running, Tried }

// id: the part, the screen of a picture, or the place of the task that is open.
@Serializable
data class Opened(val body: Body, val id: String = "")

// A subtask has the place of its task and its own in that task's list.
fun subtaskId(task: Int, at: Int) = "$task/$at"

private fun taskOf(id: String) = id.substringBefore('/')

private fun <T> List<T>.at(id: String): T? = id.substringAfter('/').toIntOrNull()?.let(::getOrNull)

fun planSubtask(plan: BuildPlan, id: String): Subtask? = planTask(plan, taskOf(id))?.subtasks?.at(id)

fun builtSubtask(b: EngineBuild, id: String): Subtask? =
    b.tasks.firstOrNull { it.n.toString() == taskOf(id) }?.subtasks?.at(id)

// What you picked and opened on the page. pick: a build's id, PICK_PLAN, or nothing for what needs you or goes on now.
// note: what you write to send the open task's screen back, null while you don't. night: you pressed Build overnight.
@Serializable
data class PagePlace(
    val pick: String = "",
    val opened: List<Opened> = emptyList(),
    val note: String? = null,
    val night: Boolean = false
)

const val PICK_PLAN = "plan"

// The page with nothing opened on it. A build that asks you something goes before a plan that waits for Build all.
fun baseOf(plan: BuildPlan?, build: EngineBuild?, pick: String): Opened? {
    val own = build?.let { Opened(Body.Running) }
    val asks = build?.needsYou == true
    val planFirst = when (pick) {
        PICK_PLAN -> true
        "" -> own == null || (plan?.started == false && !asks)
        else -> own == null
    }
    return if (plan != null && planFirst) Opened(Body.Plan) else own
}

private fun isOnPlan(o: Opened, plan: BuildPlan) = when (o.body) {
    Body.Part -> plan.parts.any { it.id == o.id }
    Body.Task -> planTask(plan, o.id) != null
    Body.Subtask -> planSubtask(plan, o.id) != null
    Body.Picture -> partOfScreen(plan, o.id) != null
    else -> false
}

private fun workAt(b: EngineBuild, id: String) = id.toIntOrNull()?.let { workOf(b, it) }

// What is opened stays only while it is there: a part a new plan dropped goes.
private fun isThere(o: Opened, base: Opened, plan: BuildPlan?, build: EngineBuild?): Boolean = when {
    base.body == Body.Plan -> plan != null && isOnPlan(o, plan)
    build == null -> false
    else -> when (o.body) {
        Body.Part -> build.parts.any { it.id == o.id }
        Body.Task -> workAt(build, o.id) != null
        Body.Agent -> workAt(build, o.id)?.hasAgent == true
        Body.Running -> true
        Body.Tried -> triedAt(build, o.id) != null
        Body.Subtask -> builtSubtask(build, o.id) != null
        Body.Picture -> build.screens.any { it.id == o.id }
        Body.Plan -> false
    }
}

fun openedOn(plan: BuildPlan?, build: EngineBuild?, place: PagePlace): List<Opened> {
    val base = baseOf(plan, build, place.pick) ?: return emptyList()
    return place.opened.filter { isThere(it, base, plan, build) }
}

fun shownOn(plan: BuildPlan?, build: EngineBuild?, place: PagePlace): Opened? =
    openedOn(plan, build, place).lastOrNull() ?: baseOf(plan, build, place.pick)

private val TASK_WORDS = mapOf(
    "building" to "Building",
    "ready" to "Waits for its merge",
    "merging" to "Merging",
    "paused" to "Paused",
    "blocked" to "Needs you",
    "aside" to "Left out",
    "done" to "Done",
    "running" to "Running"
)

// The state of a task or step in words. One this app does not know reads as waiting.
fun taskWord(state: String) = TASK_WORDS[state] ?: "Waiting"

// A page on the way to the open one. opened: what is open on it.
data class Crumb(val label: String, val opened: List<Opened>)

// The way from the plan or build to the open page, which is the last.
fun wayTo(plan: BuildPlan?, build: EngineBuild?, place: PagePlace): List<Crumb> {
    val opened = openedOn(plan, build, place)
    return when (baseOf(plan, build, place.pick)?.body) {
        null -> emptyList()
        Body.Plan -> plan?.let { planWay(it, opened) }
        else -> build?.let { buildWay(it, opened) }
    }.orEmpty()
}

private fun List<Crumb>.then(label: String?, o: Opened) =
    if (label.isNullOrEmpty()) this else this + Crumb(label, last().opened + o)

private fun planWay(plan: BuildPlan, opened: List<Opened>): List<Crumb> {
    val root = listOf(Crumb(plan.title, emptyList()))
    val o = opened.lastOrNull() ?: return root

    // The only part has the page of the plan.
    fun at(part: PlanPart?): List<Crumb> {
        val name = part?.takeIf { plan.parts.size > 1 }?.name
        return root.then(name, Opened(Body.Part, part?.id.orEmpty()))
    }
    return when (o.body) {
        Body.Part -> at(plan.parts.firstOrNull { it.id == o.id })
        Body.Picture -> {
            val part = partOfScreen(plan, o.id)
            at(part).then(part?.screens?.firstOrNull { it.id == o.id }?.name, o)
        }
        Body.Subtask -> planWay(plan, listOf(Opened(Body.Task, taskOf(o.id)))).then(planSubtask(plan, o.id)?.name, o)
        Body.Task -> at(partOfTask(plan, o.id)).then(planTask(plan, o.id)?.name, o)
        else -> root
    }
}

private fun buildWay(b: EngineBuild, opened: List<Opened>): List<Crumb> {
    val root = listOf(Crumb(b.title, emptyList()))
    val o = opened.lastOrNull() ?: return root
    fun at(part: BuildPart?): List<Crumb> {
        val name = part?.takeIf { onlyFeature(b) == null }?.name
        return root.then(name, Opened(Body.Part, part?.id.orEmpty()))
    }
    return when (o.body) {
        Body.Part -> at(b.parts.firstOrNull { it.id == o.id })
        Body.Task -> taskWay(b, o, ::at) ?: root
        Body.Subtask -> buildWay(b, listOf(Opened(Body.Task, taskOf(o.id)))).then(builtSubtask(b, o.id)?.name, o)
        // Over the page it was opened from.
        Body.Picture -> {
            val screen = b.screens.firstOrNull { it.id == o.id }
            val under = opened.dropLast(1)
            val way = if (under.isEmpty()) at(b.parts.firstOrNull { it.id == screen?.part }) else buildWay(b, under)
            way.then(screen?.name, o)
        }
        Body.Tried -> at(b.parts.firstOrNull { it.id == o.id }).then("Open it", o)
        Body.Agent -> buildWay(b, opened.dropLast(1).ifEmpty { listOf(Opened(Body.Task, o.id)) }).then("Session", o)
        else -> root
    }
}

private fun taskWay(b: EngineBuild, o: Opened, at: (BuildPart?) -> List<Crumb>): List<Crumb>? {
    val n = o.id.toIntOrNull()?.let { homeOf(b, it) } ?: return null
    val over = stepOver(b, n)
    return at(featureOf(b, n)).then(over?.second, Opened(Body.Task, "${over?.first}"))
        .then(workRow(b, n, emptySet())?.name, o)
}
