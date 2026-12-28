package no.pradhan.agentview.nativeapp.chat.buildpage.night

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.TimeDialog
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.answerPlan
import no.pradhan.agentview.nativeapp.chat.buildpage.Answering
import no.pradhan.agentview.nativeapp.chat.buildpage.AskPanel
import no.pradhan.agentview.nativeapp.chat.buildpage.Body
import no.pradhan.agentview.nativeapp.chat.buildpage.BuildPage
import no.pradhan.agentview.nativeapp.chat.buildpage.CardTitle
import no.pradhan.agentview.nativeapp.chat.buildpage.Choice
import no.pradhan.agentview.nativeapp.chat.buildpage.ChoiceBox
import no.pradhan.agentview.nativeapp.chat.buildpage.PageText
import no.pradhan.agentview.nativeapp.chat.buildpage.PickLine
import no.pradhan.agentview.nativeapp.chat.buildpage.Question
import no.pradhan.agentview.nativeapp.chat.buildpage.UnderGiven
import no.pradhan.agentview.nativeapp.chat.buildpage.WriteField
import no.pradhan.agentview.nativeapp.chat.composer.answeredLine
import no.pradhan.agentview.nativeapp.net.BuildPlan
import no.pradhan.agentview.nativeapp.net.NightQuestion
import no.pradhan.agentview.nativeapp.net.PlanActs
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.Markdown

// The stop times to pick from, the first one chosen. Any other is set with the clock.
private const val HOUR = 60
private const val SEVEN = 7 * HOUR
private val MORNINGS = listOf(SEVEN, SEVEN + HOUR)

private val ALWAYS = listOf(
    "It starts looking when your own features are built or wait for you.",
    "It tries the built app, and reads what the reviews found and the open tasks on the Board.",
    "It adds one thing at a time, as its own feature, and says why.",
    "A bug or a small change is built and reviewed like your own features.",
    "A new feature or a new layout is drawn and planned first, then built too.",
    "It goes on until the stop time."
).joinToString("\n") { "- $it" }

// Build overnight, in place of the plan: what could stop the night, one question at a time, then when it stops.
@Composable
internal fun NightPage(page: BuildPage, plan: BuildPlan, modifier: Modifier = Modifier) = Column(modifier) {
    val (given, open) = plan.before.partition { page.hub.answers.of(nightKey(plan, it)) != null }
    val question = open.firstOrNull()
    // How many there were when it was opened. The stop time comes after them.
    val asked = rememberSaveable(plan.slug) { open.size }.coerceAtLeast(open.size)
    val step = "${asked - open.size + 1} of ${asked + 1}".takeIf { asked > 0 }
    // What you wrote is there again after an Undo.
    val kept = rememberSaveableStateHolder()
    var night by rememberSaveable(plan.slug, stateSaver = NightSet.saver) {
        mutableStateOf(NightSet(MORNINGS.first(), false, plan.more))
    }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        UnderGiven(page, given.map { nightKey(plan, it) }) {
            kept.SaveableStateProvider(question?.id.orEmpty()) {
                if (question == null) {
                    SetNight(plan, night, step) { night = it }
                } else {
                    Rest(Unit) { Before(page, plan, question, step) }
                }
            }
        }
    }
    if (question == null) StartNight(page, plan, night)
}

private fun nightKey(plan: BuildPlan, q: NightQuestion) = "${plan.slug} ${q.id}"

@Composable
private fun Before(page: BuildPage, plan: BuildPlan, q: NightQuestion, step: String?) {
    val settle = { answer: String ->
        val line = answeredLine(listOf(answer))
        page.hub.answerPlan(nightKey(plan, q), page.chat, plan.slug, line, PlanActs.settle(q.id, answer))
    }
    // The command itself says what Allow does.
    val said = if (q.kind == "command") q.needs.answers.reversed() else emptyList()
    val two = said.map { a -> Choice(a.text) { settle(a.text) } }
    AskPanel(
        page,
        plan,
        Question(q.task, askedBy(plan, q), q.needs),
        Answering(two, own = q.kind == "question") { text, _ -> settle(text) },
        after = step,
        onFrom = q.task?.let { n ->
            {
                page.night(false)
                page.open(Body.Task, "$n")
            }
        }
    )
}

// When the night ends. prompt: what to look for once all is built, null to stop then.
private data class NightSet(val time: Int, val looks: Boolean, val words: String) {
    val prompt get() = words.trim().takeIf { looks }

    companion object {
        val saver = listSaver<NightSet, Any>(
            { listOf(it.time, it.looks, it.words) },
            { NightSet(it[0] as Int, it[1] as Boolean, it[2] as String) }
        )
    }
}

@Composable
private fun SetNight(plan: BuildPlan, night: NightSet, step: String?, onSet: (NightSet) -> Unit) =
    Column(Modifier.padding(vertical = Tokens.sp4), Arrangement.spacedBy(Tokens.sp5)) {
        val words = Modifier.padding(horizontal = Tokens.headPad)
        Column(words) {
            if (step != null) Text(step, style = Type.footnote, color = palette.fgMuted)
            CardTitle("Until when may it build?")
        }
        Times(night.time) { onSet(night.copy(time = it)) }
        WhenBuilt(night.looks) { onSet(night.copy(looks = it)) }
        if (night.looks) {
            Text("What should it look for?", words, style = Type.body, color = palette.fg)
            Box(Modifier.padding(horizontal = Tokens.listPad)) {
                WriteField(night.words, { onSet(night.copy(words = it)) }, "Write what to try and look for")
            }
            Box(words) { Always() }
        }
        if (plan.battery) {
            val battery = "The Mac runs on its battery. Plug it in for the night."
            Text(battery, words, style = Type.footnote, color = palette.fgMuted)
        }
    }

@Composable
private fun Times(time: Int, onTime: (Int) -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    val other = time !in MORNINGS
    ChoiceBox(Modifier.padding(horizontal = Tokens.listPad)) {
        MORNINGS.forEach { at -> PickLine(hhmm(at), "", on = at == time) { onTime(at) } }
        PickLine(if (other) hhmm(time) else "Another time", "", on = other) { open = true }
    }
    if (!open) return
    val close = { open = false }
    TimeDialog("Stop at", time / HOUR, time % HOUR, "Set", "Cancel", { h, m ->
        onTime(h * HOUR + m)
        close()
    }, close, close)
}

@Composable
private fun WhenBuilt(looks: Boolean, onLooks: (Boolean) -> Unit) = ChoiceBox(
    Modifier.padding(horizontal = Tokens.listPad)
) {
    var open by remember { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().heightIn(min = Tokens.touch).clickable(onClickLabel = "Change it") { open = true }
            .padding(horizontal = Tokens.sp6, vertical = Tokens.sp5),
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
        verticalAlignment = Alignment.CenterVertically
    ) {
        val name = Type.body.copy(fontWeight = FontWeight.Medium)
        Text("When all is built", Modifier.weight(1f), style = name, color = palette.fg)
        Box {
            Text(if (looks) MORE else STOP, style = Type.body, color = palette.fgMuted)
            Menu(open, { open = false }, round = true) {
                listOf(STOP to false, MORE to true).forEach { (label, to) ->
                    MenuItem(label, if (to) "search" else "debug-stop", {
                        open = false
                        onLooks(to)
                    }, checked = to == looks)
                }
            }
        }
        TileworkIcon("chevron-down", null, Tokens.iconSm, tint = palette.fgMuted)
    }
}

private const val STOP = "Stop"
private const val MORE = "Find more work"

@Composable
private fun StartNight(page: BuildPage, plan: BuildPlan, night: NightSet) {
    var sending by remember(plan) { mutableStateOf(false) }
    val start = {
        sending = true
        page.tellPlan(PlanActs.approve(plan, hhmm(night.time), night.prompt)) { taken ->
            // Goes on to the build, also when you had picked the plan.
            if (taken) page.pick("") else sending = false
        }
    }
    val why = page.notes.waits(plan)
    val free = why == null && !page.hub.readOnly
    if (why != null) PageText(why, Type.footnote, palette.fgMuted)
    FootButtons(page.hub.shell.snackFloor) {
        val enabled = free && !sending && night.prompt?.isEmpty() != true
        FootButton("Build overnight", start, filled = true, enabled = enabled)
    }
}

private fun hhmm(minutes: Int) = "%02d:%02d".format(minutes / HOUR, minutes % HOUR)

@Composable
private fun Always() = Column {
    var open by rememberSaveable { mutableStateOf(false) }
    Row(
        Modifier.heightIn(min = Tokens.touch).clickable { open = !open },
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp2),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text("What it always does", style = Type.body, color = palette.fgMuted)
        TileworkIcon(if (open) "chevron-down" else "chevron-right", null, Tokens.iconSm, tint = palette.fgMuted)
    }
    if (open) Markdown(ALWAYS)
}
