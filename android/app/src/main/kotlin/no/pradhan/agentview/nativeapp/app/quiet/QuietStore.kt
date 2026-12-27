package no.pradhan.agentview.nativeapp.app.quiet

import android.app.Application
import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import no.pradhan.agentview.nativeapp.net.PrefsKeyValue
import no.pradhan.agentview.nativeapp.net.decodeOrKeep
import no.pradhan.agentview.nativeapp.net.protocolJson

private const val KEY = "quietNights"
private const val OLD_KEY = "quietHours"

// The hours of the quiet nights this phone has. `changed` runs after each new value.
class QuietStore(private val app: Application, private val changed: (Application) -> Unit = ::nightTurned) {
    private val prefs = app.getSharedPreferences("agentview", Context.MODE_PRIVATE)
    private val kv = PrefsKeyValue(prefs)
    private val one = Mutex()
    private val hours = MutableStateFlow(first())
    val now: StateFlow<Quiet> get() = hours

    // Which devices still have older hours, as a sentence.
    val waits = MutableStateFlow("")

    private fun first(): Quiet {
        val old = prefs.getString(OLD_KEY, null)
        if (old != null && prefs.getString(KEY, null) == null) {
            save(oldQuiet(old))
            prefs.edit().remove(OLD_KEY).apply()
        }
        return kv.decodeOrKeep(KEY, Quiet.serializer(), DEFAULT_QUIET)
    }

    private fun save(q: Quiet) = kv.put(KEY, protocolJson.encodeToString(Quiet.serializer(), q))

    private fun put(q: Quiet) {
        save(q)
        hours.value = q
    }

    // Only when they are newer than those it has. True when it did.
    fun take(q: Quiet): Boolean {
        synchronized(this) {
            if (!q.valid || q.at <= hours.value.at) return false
            put(q)
        }
        changed(app)
        return true
    }

    // Its time is always later than the known one, so a clock that is behind can't lose it.
    fun change(at: Long = System.currentTimeMillis(), edit: (Quiet) -> Quiet) {
        synchronized(this) {
            val was = hours.value
            put(edit(was).copy(at = maxOf(at, was.at + 1)))
        }
        changed(app)
    }

    // The Mac and the phone both have the newest hours after it.
    suspend fun sync(net: QuietNet, readOnly: Boolean = false) = one.withLock {
        suspend fun read() = net.read(now.value.at.takeUnless { readOnly })
        var page = read()
        if (take(page.quiet)) page = read()
        if (now.value.at > page.quiet.at && !readOnly) {
            page = net.save(now.value)
            take(page.quiet)
        }
        waits.value = page.waits
    }
}

private var current: Pair<Context, QuietStore>? = null

@Synchronized fun quietOf(context: Context): QuietStore {
    val app = context.applicationContext as Application
    current?.let { (of, store) -> if (of === app) return store }
    return QuietStore(app).also { current = app to it }
}
