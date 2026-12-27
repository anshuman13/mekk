package no.pradhan.agentview.nativeapp.ops.pulls

import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE

// The session whose project the pull request is read in: the shown one when it is there, else the one used last.
private fun Hub.sessionFor(p: PullRequest): String? {
    val st = store.state.value
    val there = st.live.filter { !it.archived && it.cwd == p.dir }
    return (there.firstOrNull { it.id == pageChat } ?: there.maxByOrNull { it.lastActive })?.id
}

// Its page reads through the open session, so that is one of its project.
internal fun Hub.openPull(p: PullRequest) {
    val chat = sessionFor(p) ?: return notify("No session is open in ${p.project} any more")
    if (pageChat != chat) open(chat)
    go(Place(PULLS_ROUTE, p.number.toString()))
}
