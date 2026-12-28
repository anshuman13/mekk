package no.pradhan.agentview.nativeapp.sessions

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuLabel
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.sessions.all.Filter

// What the lists of sessions show: one project or all, a status, and how they are grouped. Sessions and All sessions
// share it.
class ListLook(project: String? = null, filter: Filter = Filter.All, byDay: Boolean = false) {
    var project by mutableStateOf(project)
    var filter by mutableStateOf(filter)
    var byDay by mutableStateOf(byDay)

    companion object {
        val Saver = listSaver<ListLook, String?>(
            { listOf(it.project, it.filter.name, it.byDay.toString()) },
            { (project, filter, day) -> ListLook(project, Filter.valueOf(filter!!), day.toBoolean()) }
        )
    }
}

// A button for each project, the last used first; a second tap shows all again. The chosen status stands before them.
@Composable
internal fun LookButtons(look: ListLook, projects: List<String>, modifier: Modifier = Modifier) = Row(
    modifier.fillMaxWidth().horizontalScroll(rememberScrollState())
        .padding(horizontal = Tokens.listPad, vertical = Tokens.sp2),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
) {
    if (look.filter != Filter.All) {
        Pill(look.filter.label, on = true, icon = "close") { look.filter = Filter.All }
    }
    for (p in projects) {
        val on = p == look.project
        Pill(folderName(p), on) { look.project = if (on) null else p }
    }
}

@Composable
private fun Pill(text: String, on: Boolean, icon: String? = null, onClick: () -> Unit) = Button(
    text,
    onClick,
    Modifier.width(IntrinsicSize.Max),
    variant = if (on) ButtonVariant.Raised else ButtonVariant.Outlined,
    size = ButtonSize.Sm,
    icon = icon
)

@Composable
internal fun LookItems(look: ListLook, close: () -> Unit) {
    MenuLabel("Status")
    for (f in Filter.entries) {
        MenuItem(f.label, "", {
            close()
            look.filter = f
        }, checked = f == look.filter)
    }
    MenuSeparator()
    MenuLabel("Group by")
    for ((label, day) in listOf("Project" to false, "Day" to true)) {
        MenuItem(label, "", {
            close()
            look.byDay = day
        }, checked = look.byDay == day)
    }
}
