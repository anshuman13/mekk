package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import io.github.anshuman13.tilework.ButtonsAcross
import io.github.anshuman13.tilework.Chip
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.net.BuildActs
import no.pradhan.agentview.nativeapp.net.BuildScreen
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.ui.FootButton

@Composable
internal fun SendBackButton(page: BuildPage) =
    FootButton("Send back", { page.note(page.unsentNote) }, enabled = !page.hub.readOnly)

// Asks what is wrong with a built screen, and with which one when there are several.
@Composable
internal fun SendBack(page: BuildPage, build: EngineBuild, screens: List<BuildScreen>) {
    val note = page.place.note ?: return
    if (screens.isEmpty()) return
    var picked by rememberSaveable(build.id) { mutableStateOf("") }
    // Until the next read of the build.
    var sending by remember(build) { mutableStateOf(false) }
    val screen = screens.firstOrNull { it.id == picked } ?: screens.first()
    Sheet({ page.note(null) }, "What is wrong?", full = false) {
        Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp6)) {
            if (screens.size > 1) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
                    verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
                ) {
                    screens.forEach { s -> Chip(s.name, { picked = s.id }, on = s === screen) }
                }
            }
            WriteField(note, page::note, "Say what to change")
            ButtonsAcross {
                FootButton(
                    "Send back",
                    {
                        sending = true
                        page.tellBuild(BuildActs.sendBack(screen.id, note.trim())) { taken ->
                            if (taken) page.noteSent() else sending = false
                        }
                    },
                    filled = true,
                    enabled = !sending && !page.hub.readOnly && note.isNotBlank()
                )
            }
        }
    }
}
