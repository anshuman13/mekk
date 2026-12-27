package no.pradhan.agentview.nativeapp.ui

import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Tokens

// The buttons at the foot of a page.
@Composable
fun FootRow(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) =
    ButtonRow(modifier.padding(vertical = Tokens.sp4), content)

@Composable
fun RowScope.Big(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    main: Boolean = true,
    on: Boolean = true,
    wide: Float = 1f
) =
    Button(
        label,
        onClick,
        modifier.weight(wide),
        if (main) ButtonVariant.Filled else ButtonVariant.Outlined,
        ButtonSize.Lg,
        enabled = on,
        fill = true
    )
