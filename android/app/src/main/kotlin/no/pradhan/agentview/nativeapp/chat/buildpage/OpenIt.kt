package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.Markdown

// The main button of what is finished. The build knows no address of the built app, so its page says where to find and
// try it. part: the id of the finished feature, empty for the whole build.
@Composable
internal fun OpenIt(page: BuildPage, part: String) =
    FootButton("Open it", { page.open(Body.Tried, part) }, filled = true)

@Composable
internal fun TriedBody(tried: Tried, modifier: Modifier = Modifier) = Column(
    modifier.verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp12)
) {
    LargeTitle("Open it")
    tried.features.forEach { (name, text) ->
        if (tried.features.size > 1) PartName(name)
        Markdown(text, Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp2))
    }
    Lines("Left for you", tried.left)
    Lines("The review fixed", tried.fixed)
    Lines("Not checked", tried.unchecked)
}

@Composable
private fun Lines(title: String, lines: List<String>) {
    if (lines.isEmpty()) return
    PartName(title)
    Markdown(lines.joinToString("\n") { "- $it" }, Modifier.padding(horizontal = Tokens.headPad))
}
