package no.pradhan.agentview.nativeapp.workspace.changes

import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import no.pradhan.agentview.nativeapp.workspace.HIDE_WS_KEY
import no.pradhan.agentview.nativeapp.workspace.compareBaseKey

// What the pages keep on this phone: the branch to compare with, and whether changes in spaces show.
internal class CompareChoice(private val prefs: SharedPreferences, private val cwd: String) {
    private val baseState = mutableStateOf(prefs.getString(compareBaseKey(cwd), null))
    private val hideWsState = mutableStateOf(prefs.getBoolean(HIDE_WS_KEY, false))

    val base get() = baseState.value
    val hideWs get() = hideWsState.value

    fun compareWith(branch: String?) {
        prefs.edit().putString(compareBaseKey(cwd), branch).apply()
        baseState.value = branch
    }

    fun toggleWs() {
        hideWsState.value = !hideWs
        prefs.edit().putBoolean(HIDE_WS_KEY, hideWs).apply()
    }
}
