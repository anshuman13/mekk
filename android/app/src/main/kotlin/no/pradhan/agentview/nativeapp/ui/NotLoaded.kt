package no.pradhan.agentview.nativeapp.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ErrorState

// The page's Mac does not answer. The line over the page says it, so what failed to load has no reason and no Retry.
val LocalAway = compositionLocalOf { false }

// Loads again by itself when the Mac is back.
@Composable
private fun WhenBack(onRetry: () -> Unit) {
    val away = LocalAway.current
    val again by rememberUpdatedState(onRetry)
    var was by remember { mutableStateOf(away) }
    LaunchedEffect(away) {
        if (was && !away) again()
        was = away
    }
}

// What could not load, with why and Retry.
@Composable
fun NotLoaded(
    title: String,
    modifier: Modifier = Modifier,
    small: Boolean = true,
    raw: String? = null,
    detail: String? = null,
    action: String = "Retry",
    onRetry: () -> Unit
) {
    WhenBack(onRetry)
    if (LocalAway.current) return ErrorState(title, modifier, detail, small = small)
    ErrorState(title, modifier, detail, small = small, raw = raw, action = action, onRetry = onRetry)
}

// The Retry of something that could not load.
@Composable
fun RetryLoad(
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    variant: ButtonVariant = ButtonVariant.Outlined,
    size: ButtonSize = ButtonSize.Md,
    fill: Boolean = false
) {
    WhenBack(onRetry)
    if (!LocalAway.current) Button("Retry", onRetry, modifier, variant, size, fill = fill)
}
