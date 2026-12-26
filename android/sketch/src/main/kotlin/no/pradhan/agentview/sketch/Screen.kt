package no.pradhan.agentview.sketch

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

// The words of a sketch, the same as on the desktop (desktop/sketch/src/parts.rs). That one refuses the unknown ones
// before a sketch gets here.
@Serializable
data class Screen(
    val app: String,
    val side: List<Nav> = emptyList(),
    val narrow: Boolean = false,
    val bar: Head? = null,
    val page: List<JsonObject>,
    // Only a window has one.
    val foot: JsonObject? = null,
    val states: List<State> = emptyList()
) {
    // The first is the screen as it mostly is.
    val names: List<String> get() = listOf("Filled") + states.map { it.name }

    fun parts(state: Int): List<JsonObject> = states.getOrNull(state - 1)?.page ?: page

    companion object {
        fun read(text: String): Screen = Json.decodeFromString(text)
    }
}

@Serializable
data class State(val name: String, val page: List<JsonObject>, val foot: JsonObject? = null)

@Serializable
data class Nav(
    val name: String,
    val icon: String,
    val on: Boolean = false,
    val count: Int = 0,
    val foot: Boolean = false
)

@Serializable
data class Head(
    val title: String,
    val under: String? = null,
    val back: Boolean = false,
    val end: List<JsonObject> = emptyList()
)

@Serializable
data class Line(
    val title: String,
    val under: String? = null,
    val icon: String? = null,
    val tick: Boolean? = null,
    val end: String? = null,
    val control: JsonObject? = null,
    val opens: Boolean = false
)

@Serializable
data class Section(val title: String, val end: List<JsonObject> = emptyList(), val body: List<JsonObject>)

@Serializable
data class Rows(val rows: List<Line>, val more: String? = null)

@Serializable
data class Press(val label: String, val icon: String? = null, val look: String = "plain", val off: Boolean = false)

@Serializable
data class Pick(val of: List<String>, val on: Int)

@Serializable
data class Note(val title: String, val tone: String = "neutral", val button: String? = null)

@Serializable
data class Mark(val text: String, val tone: String = "neutral")

@Serializable
data class Grid(val columns: List<String>, val rows: List<List<String>>)

@Serializable
data class Input(val label: String, val value: String = "", val help: String? = null)

@Serializable
data class Work(val label: String, val done: Float)

@Serializable
data class Code(val text: String, val lang: String = "")

@Serializable
data class Fresh(val name: String, val what: String)

@Serializable
data class Nothing(val icon: String, val title: String, val text: String)

inline fun <reified T> JsonElement.read(): T = Json.decodeFromJsonElement(kotlinx.serialization.serializer<T>(), this)
