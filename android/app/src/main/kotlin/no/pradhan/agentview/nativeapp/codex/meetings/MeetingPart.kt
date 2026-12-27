package no.pradhan.agentview.nativeapp.codex.meetings

import no.pradhan.agentview.nativeapp.codex.Row

// The sections of a meeting's page below its line, and in which order they show.
enum class MeetingPart { Waits, Notes, Summary, Actions, Decisions, Room, NewAction, Links, More }

// has is the sections with something in them; a section without content does not show. Before and during a meeting who
// waits for what and the notes come first. Notes always show, as you still write them. One that is over has a page of
// its own (after/AfterPage.kt).
fun meetingParts(state: MState, event: Boolean, has: Set<MeetingPart>): List<MeetingPart> {
    val ahead = state == MState.Upcoming || state == MState.Live
    val order = when {
        event -> listOf(MeetingPart.Notes, MeetingPart.Actions, MeetingPart.NewAction, MeetingPart.Links)
        ahead -> listOf(MeetingPart.Waits, MeetingPart.Notes) + RECORD + MeetingPart.Room + MeetingPart.More
        else -> listOf(MeetingPart.Notes) + RECORD + MeetingPart.More
    }
    return order.filter { it in has || it in ALWAYS }
}

private val RECORD = listOf(MeetingPart.Summary, MeetingPart.Actions, MeetingPart.Decisions)
private val ALWAYS = setOf(MeetingPart.Notes, MeetingPart.NewAction, MeetingPart.More)

// What is open, then what you have not confirmed, then what is done.
fun yourActions(all: List<Row>): List<Row> =
    all.filter { it.status in ACTION_ORDER }.sortedBy { ACTION_ORDER.indexOf(it.status) }

private val ACTION_ORDER = listOf("open", "suggested", "done")
