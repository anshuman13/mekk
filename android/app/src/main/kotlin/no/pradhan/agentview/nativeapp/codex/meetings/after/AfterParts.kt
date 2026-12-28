package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// The pages behind a meeting that is over. said is what a search found in the transcript.
@Composable
internal fun MeetingPartPage(c: MeetingCtx, part: AfterPart, said: String?) {
    val v = rememberAfter(c)
    when (part) {
        AfterPart.Transcript -> TranscriptPart(c, said)
        AfterPart.FollowUp -> FollowUpPart(c, v.all)
        AfterPart.Notes -> {
            val focus = remember { FocusRequester() }
            PartPage(c, part) {
                LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(vertical = Tokens.sp4)) {
                    notesSection(c, v, focus, headed = false)
                }
            }
        }
    }
}

// The way back has the meeting's name.
@Composable
internal fun PartPage(
    c: MeetingCtx,
    part: AfterPart,
    line: String? = null,
    actions: (@Composable RowScope.() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit
) = Column(Modifier.fillMaxSize()) {
    WhereHeader("calendar", meetingTitle(c.m), c.to.back, actions)
    LargeTitle(part.label)
    if (line != null) PageLine(line)
    content()
}
