package no.pradhan.agentview.nativeapp.app

import io.github.anshuman13.tilework.SnackFloor
import io.github.anshuman13.tilework.SnackState
import kotlinx.coroutines.flow.MutableStateFlow
import no.pradhan.agentview.nativeapp.app.address.AddressAsk
import no.pradhan.agentview.nativeapp.chat.chats.ChatTrail
import no.pradhan.agentview.nativeapp.chat.composer.BoxAsk
import no.pradhan.agentview.nativeapp.codex.PageAsk
import no.pradhan.agentview.nativeapp.codex.meetings.Heard
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingShow
import no.pradhan.agentview.nativeapp.net.Away

// A build's spec and the build's chat.
data class SpecLink(val path: String, val chat: String)

// Screen flags the shell and the screens share: whether the switch between the parts shows and the sheets the shell
// opens.
class ShellState {
    // The page shows the open chat's transcript (showsChat).
    val chatShows = MutableStateFlow(false)

    // Another app wants the phone to use this address (app/address).
    val address = MutableStateFlow<AddressAsk?>(null)

    // A page is open without the switch between the parts (NoParts).
    val navHidden = MutableStateFlow(false)

    // What the box of the page that opens now does first.
    val boxAsk = MutableStateFlow<BoxAsk?>(null)

    // What the pages of the history show, for a chat that asks.
    val pages = OpenPages()

    // The transcript is scrolled down, so the bars around it make room.
    val reading = MutableStateFlow(false)

    // The chats the swipes on the title went through.
    var trail = ChatTrail()
    val addTask = MutableStateFlow(false)

    // A link opens the brief of the morning, taken by the thread.
    val openBrief = MutableStateFlow(false)

    // Its Go through it shows the first thing at once. True until the thread has read what there is.
    val goThrough = MutableStateFlow(false)

    // The task a link opens, taken by Tasks.
    val openTask = MutableStateFlow<String?>(null)

    // What the last search of All meetings found in the transcripts.
    val heard = MutableStateFlow<Heard?>(null)

    // What the Meetings menu picked; the app starts on Coming up.
    val meetingView = MutableStateFlow(MeetingShow.Coming)

    // Opens the menu, taken by it (app/menu).
    val menu = MutableStateFlow(false)

    // What has been out of reach long enough to say so. Mordin counts only on his pages.
    val away = MutableStateFlow(Away.No)

    // The Status sheet, opened from the thread's fault line and Tools.
    val status = MutableStateFlow(false)
    val snackFloor = SnackFloor()

    // The note at the bottom, which a page over the whole window shows too, as it covers the one of the shell.
    val snack = SnackState()

    // The sheet the Mordin tab's header asked its page for.
    val pageAsk = MutableStateFlow<PageAsk?>(null)

    // A build's spec to open, taken by the shell.
    val spec = MutableStateFlow<SpecLink?>(null)

    // The session of the chat the shown side chat was copied from.
    val mainOf = MutableStateFlow<String?>(null)
}
