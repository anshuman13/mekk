package no.pradhan.agentview.nativeapp.workspace

import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.readFile
import no.pradhan.agentview.nativeapp.app.hub.sketchPictures
import no.pradhan.agentview.sketch.Screen

// A sketch as it was read. page: the file, or the pictures of a drawn one, whose screen the app can draw itself.
// problem: "gone" or "large".
internal class ReadSketch(val page: String = "", val screen: Screen? = null, val problem: String? = null) {
    val forPhone get() = screen?.app == "phone"
}

internal suspend fun Hub.readSketch(path: String): ReadSketch {
    val f = readFile(path)
    val problem = if (f.error != null) "gone" else sketchProblem(f.content.length, f.mtime, f.binary)
    return when {
        problem != null -> ReadSketch(problem = problem)
        !isDrawn(path) -> ReadSketch(f.content)
        // The server refuses a sketch with an unknown part, so what is read after it can be drawn.
        else -> ReadSketch(sketchPictures(path), Screen.read(f.content))
    }
}
