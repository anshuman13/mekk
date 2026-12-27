package no.pradhan.agentview.nativeapp.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.themeShape

// What is known of a thing, as chips under its title. The whole line opens more where there is more.
@Composable
fun ChipLine(
    modifier: Modifier = Modifier,
    label: String? = null,
    onOpen: (() -> Unit)? = null,
    content: @Composable () -> Unit
) {
    val look = themeShape.panel
    Row(
        modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp2).fillMaxWidth()
            .clip(RoundedCornerShape(look.corner)).background(look.fill(palette))
            .then(
                onOpen?.let { Modifier.clickable(role = Role.Button, onClickLabel = label, onClick = it) } ?: Modifier
            )
            .padding(horizontal = Tokens.sp4, vertical = Tokens.sp3),
        verticalAlignment = Alignment.CenterVertically
    ) {
        FlowRow(
            Modifier.weight(1f),
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp3),
            verticalArrangement = Arrangement.spacedBy(Tokens.sp2),
            itemVerticalAlignment = Alignment.CenterVertically
        ) { content() }
        if (onOpen != null) TileworkIcon("chevron-right", null, Tokens.iconSm, tint = palette.fgMuted)
    }
}
