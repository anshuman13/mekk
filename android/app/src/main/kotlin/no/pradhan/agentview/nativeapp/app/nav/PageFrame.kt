package no.pradhan.agentview.nativeapp.app.nav

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import no.pradhan.agentview.nativeapp.ui.FootFade

// What stands around a list: the header with what its dots have, and the box under it.
class PageFrame(
    val top: @Composable (menu: (@Composable ColumnScope.(close: () -> Unit) -> Unit)?) -> Unit,
    val foot: @Composable () -> Unit
)

@Composable
internal fun Framed(
    frame: PageFrame,
    menu: (@Composable ColumnScope.(close: () -> Unit) -> Unit)? = null,
    content: @Composable () -> Unit
) = Column(Modifier.fillMaxSize()) {
    frame.top(menu)
    Box(Modifier.weight(1f)) {
        content()
        FootFade()
    }
    frame.foot()
}
