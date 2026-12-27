package no.pradhan.agentview.nativeapp.workspace.changes

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.flow.first
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.branchDiff
import no.pradhan.agentview.nativeapp.app.hub.changes
import no.pradhan.agentview.nativeapp.app.hub.commitDetails
import no.pradhan.agentview.nativeapp.app.hub.commitDiff
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.codex.wiki.agoText
import no.pradhan.agentview.nativeapp.ops.pulls.close
import no.pradhan.agentview.nativeapp.sessions.mark
import no.pradhan.agentview.nativeapp.ui.ChipLine
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.codeWrap
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.workspace.BranchDiff
import no.pradhan.agentview.nativeapp.workspace.CardEnd
import no.pradhan.agentview.nativeapp.workspace.DiffCodeLine
import no.pradhan.agentview.nativeapp.workspace.DiffHead
import no.pradhan.agentview.nativeapp.workspace.DiffRow
import no.pradhan.agentview.nativeapp.workspace.GapLine
import no.pradhan.agentview.nativeapp.workspace.PrFile
import no.pradhan.agentview.nativeapp.workspace.diffCard
import no.pradhan.agentview.nativeapp.workspace.langOf
import no.pradhan.agentview.nativeapp.workspace.patchRows
import no.pradhan.agentview.nativeapp.workspace.rememberDiffs
import no.pradhan.agentview.nativeapp.workspace.withGaps

// One commit: its title, its number and time, its message, and its files with their changes under each other.
@Composable
internal fun CommitView(hub: Hub, hash: String, origin: String?, choice: CompareChoice, onBack: () -> Unit) {
    val (about, readAbout) = rememberLoad(hash) { hub.commitDetails(hash) }
    val (diff, readDiff) = rememberLoad(hash, choice.hideWs) { hub.commitDiff(hash, choice.hideWs) }
    val copy = rememberCopyText()
    val link = openLink()
    val url = commitUrl(origin, hash)
    val said = about.data
    FilesPage(said?.author.orEmpty(), diff, readDiff, onBack, { close ->
        MenuItem("Copy hash", "copy", {
            close()
            copy(hash, "Hash")
        })
        if (url != null) {
            MenuItem("Open on GitHub", "link-external", {
                close()
                link(url)
            })
        }
        SpacesItem(choice, close)
    }) {
        LoadState("the commit", about, readAbout)
        if (said != null) {
            LargeTitle(said.message.lineSequence().first(), lines = Int.MAX_VALUE)
            ChipLine {
                PropChip(hash.take(HASH), icon = "git-commit")
                PropChip(agoText(said.at, System.currentTimeMillis()), icon = "clock")
            }
            val text = said.message.substringAfter('\n', "").trim()
            if (text.isNotEmpty()) {
                Text(text, Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp4), style = Type.body)
            }
        }
    }
}

private const val HASH = 7

// What the branch changed since another one.
@Composable
internal fun ComparePage(hub: Hub, choice: CompareChoice, onBases: () -> Unit, onBack: () -> Unit) {
    val (diff, reload) = rememberLoad(choice.base, choice.hideWs) { hub.branchDiff(choice.base, choice.hideWs) }
    FilesPage("Compare", diff, reload, onBack, { close ->
        MenuItem("Compare with another branch", "git-branch", {
            close()
            onBases()
        })
        SpacesItem(choice, close)
    }) {
        diff.data?.let { LargeTitle("Changed since ${it.base}") }
    }
}

@Composable
private fun SpacesItem(choice: CompareChoice, close: () -> Unit) = MenuItem("Hide changes in spaces", "", {
    close()
    choice.toggleWs()
}, checked = choice.hideWs)

@Composable
private fun FilesPage(
    title: String,
    load: Loaded<BranchDiff>,
    onRetry: () -> Unit,
    onBack: () -> Unit,
    menu: @Composable ColumnScope.(close: () -> Unit) -> Unit,
    head: @Composable ColumnScope.() -> Unit
) {
    BackHandler(onBack = onBack)
    val patches = rememberDiffs(load.data?.diff)
    val rows = remember(patches) { patches.orEmpty().mapValues { (_, p) -> withGaps(patchRows(p)) } }
    val scroll = rememberScrollState()
    Column(Modifier.fillMaxSize()) {
        FloatingHeader(
            onBack = onBack,
            shown = { 1f },
            title = { OneLine(title, Modifier.weight(1f, fill = false), Type.headline, palette.fgStrong) },
            actions = { RoundMore(menu) }
        )
        LazyColumn(Modifier.fillMaxSize()) {
            item { Column { head() } }
            item { LoadState("the changes", load, onRetry) }
            val files = load.data?.files.orEmpty()
            if (load.data != null && files.isEmpty()) item { HintLine("No changes") }
            if (patches != null) files.forEach { f -> fileCard(f, rows[f.path].orEmpty(), scroll) }
            item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
        }
    }
}

private fun LazyListScope.fileCard(f: PrFile, rows: List<DiffRow>, scroll: ScrollState) {
    item(key = "head ${f.path}") { DiffHead(f, Modifier.padding(top = Tokens.sp4)) }
    if (rows.isEmpty()) {
        item(key = "none ${f.path}") {
            Column(Modifier.diffCard().fillMaxWidth()) { HintLine("This file has no lines to show") }
        }
    }
    val digits = (rows.maxOfOrNull { it.no } ?: 0).toString().length
    itemsIndexed(rows, key = { i, _ -> "${f.path} $i" }, contentType = { _, _ -> "row" }) { _, r ->
        Column(Modifier.diffCard()) {
            if (r.line.mark == '@') {
                GapLine(r.line.text, last = r === rows.last())
            } else {
                DiffCodeLine(r.line, langOf(f.path), codeWrap, scroll, number = r.no.toString().padStart(digits))
            }
        }
    }
    item(key = "end ${f.path}") { CardEnd() }
}
