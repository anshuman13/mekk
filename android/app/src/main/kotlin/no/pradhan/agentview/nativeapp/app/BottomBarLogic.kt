package no.pradhan.agentview.nativeapp.app

const val SPEC_ROUTE = "spec"
const val DESIGN_ROUTE = "design"

// The messages of a chat that the agent has not read.
const val WAITING_ROUTE = "waiting"

// What is wrong with the Mac in use, or with Mordin's when the id is MORDINS.
const val AWAY_ROUTE = "away"
const val MORDINS = "mordin"

// All work of a chat, and the page of one piece of it: an agent, a command or an earlier part of the chat.
const val WORK_ROUTE = "work"
const val PIECE_ROUTE = "piece"

// The changes of a turn of a chat, one at a time.
const val CHANGES_ROUTE = "changes"

// What a review found, one at a time.
const val FINDINGS_ROUTE = "findings"

// A saved chat while it opens. The chat takes its place.
const val SAVED_ROUTE = "saved"

// A task of the Board by its key, or the one that is being written.
const val CARD_ROUTE = "card:"
const val NEW_CARD = CARD_ROUTE + "new"

// The search for a task of the Board.
const val FIND_CARD = CARD_ROUTE + "find"

// A project by its name, without one the tasks that have none.
const val PROJECT_ROUTE = "project:"

// A chat and the pages over it.
private val CHAT_ROUTES =
    setOf(
        CHAT_ROUTE,
        NEW_ROUTE,
        WORK_ROUTE,
        PIECE_ROUTE,
        CHANGES_ROUTE,
        FINDINGS_ROUTE,
        SAVED_ROUTE,
        SPEC_ROUTE,
        DESIGN_ROUTE,
        WAITING_ROUTE
    )

fun overChat(route: String) = route in CHAT_ROUTES

// The switch between the parts is under their tabs. `hidden` is a page a tab has open over itself, such as All chats.
fun barShown(at: Place, hidden: Boolean) = !hidden && at.tab != null
