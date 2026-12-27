package no.pradhan.agentview.nativeapp.ops.pulls

import no.pradhan.agentview.nativeapp.app.hub.newChat
import no.pradhan.agentview.nativeapp.app.hub.pulls.fixPull
import no.pradhan.agentview.nativeapp.app.hub.pulls.openPull
import no.pradhan.agentview.nativeapp.app.hub.pulls.solvePull
import no.pradhan.agentview.nativeapp.folders.showFolderChanges

// What goes to GitHub at once, and the sessions that help with a pull request.
// GitHub merges the commit that shows once nothing stands in the way, or waits no longer.
fun PullReading.setAuto(on: Boolean) = send("auto", autoBody(on, sha, wayOf(review.merge?.way).id))

fun PullReading.close() = send("close", "{}", onSent)

fun PullReading.askFor(name: String) = send("ask-for", askForBody(name))

fun PullReading.rerun(url: String) = send("rerun", rerunBody(url))

fun PullReading.fix() {
    making = "Reading what failed"
    hub.fixPull(number) { start(it, helps = true) }
}

fun PullReading.solve() {
    making = "Getting the branch ready"
    hub.solvePull(number, self = false) { start(it, helps = true) }
}

// Begins the merge in the folder of the branch, whose changes then show the lines of both sides.
fun PullReading.solveSelf() {
    making = "Getting the newest into the branch"
    hub.solvePull(number, self = true) { got ->
        making = ""
        got?.let { hub.showFolderChanges(it.cwd) }
    }
}

// The branch in a new session with a folder of its own, so no other one's folder changes its branch.
fun PullReading.openBranch() {
    making = "Making a folder for the branch"
    hub.openPull(number) { start(it) }
}

private fun PullReading.start(chat: PullChat?, helps: Boolean = false) {
    making = ""
    chat ?: return
    if (helps) hub.pullHelpers[hub.pageChat to number] = chat.cwd
    hub.newChat(cwd = chat.cwd, draft = chat.text)
}
