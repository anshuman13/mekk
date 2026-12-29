package no.pradhan.agentview.nativeapp.chat.transcript

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.intOrNull
import no.pradhan.agentview.nativeapp.ui.LocalOpenFile

private data class Place(val path: String, val from: Int, val to: Int, val title: String, val note: String) {
    val lines get() = "${path.substringAfterLast('/')} ${if (from == to) "$from" else "$from-$to"}"
}

private fun placesOf(input: JsonObject): List<Place> =
    (input["places"] as? JsonArray).orEmpty().filterIsInstance<JsonObject>().map {
        val number = { k: String -> (it[k] as? JsonPrimitive)?.intOrNull ?: 1 }
        Place(it.s("path"), number("from"), number("to"), it.s("title"), it.s("note"))
    }

// The places in the code an answer explains, each with its note. A tap opens the file at its line.
@Composable
internal fun ExplainedPlaces(it: Item.Step) {
    val places = remember(it.use) { placesOf(it.use.input) }
    val open = LocalOpenFile.current
    if (places.isEmpty()) return
    Group {
        places.forEachIndexed { i, p ->
            if (i > 0) Hairline(lead = true)
            ListRow(
                p.title,
                "${p.lines}\n${p.note}",
                leading = { Text("${i + 1}", style = Type.body, color = palette.fgMuted) },
                onClick = open?.let { { it(p.path, p.from) } }
            )
        }
    }
}
