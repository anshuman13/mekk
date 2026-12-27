package no.pradhan.agentview.nativeapp.codex.tasks

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Chip
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.codex.PERSONAL
import no.pradhan.agentview.nativeapp.codex.WORK
import no.pradhan.agentview.nativeapp.codex.profileLabel

// What was read from a new task's words. A tap on the time takes it off.
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ReadChips(
    new: NewTask,
    now: Long,
    onOff: (String) -> Unit,
    modifier: Modifier = Modifier,
    side: @Composable () -> Unit
) = FlowRow(
    modifier,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
    itemVerticalAlignment = Alignment.CenterVertically
) {
    val words = new.words
    if (words == null) {
        Chip(new.whenRead(now), null)
    } else {
        Chip(
            new.whenRead(now),
            { onOff(words) },
            trailingIcon = "close",
            trailingLabel = "Take off the time"
        )
    }
    side()
    new.more.forEach { Chip(it, null) }
}

@Composable
fun SideChip(profile: String, modifier: Modifier = Modifier, onPick: (String) -> Unit) =
    Chip(profileLabel(profile), { onPick(if (profile == WORK) PERSONAL else WORK) }, modifier)
