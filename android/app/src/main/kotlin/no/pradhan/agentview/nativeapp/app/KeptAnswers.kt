package no.pradhan.agentview.nativeapp.app

import android.app.AlarmManager
import android.app.Application
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import no.pradhan.agentview.nativeapp.NoticeReceiver
import no.pradhan.agentview.nativeapp.app.waiting.Offer
import no.pradhan.agentview.nativeapp.app.waiting.answeredBy
import no.pradhan.agentview.nativeapp.app.waiting.arrivedAs
import no.pradhan.agentview.nativeapp.app.waiting.howAnswered
import no.pradhan.agentview.nativeapp.app.waiting.waitingOf
import no.pradhan.agentview.nativeapp.codex.slack.stopReplies
import no.pradhan.agentview.nativeapp.net.Api
import no.pradhan.agentview.nativeapp.net.BuildApi
import no.pradhan.agentview.nativeapp.net.PrefsKeyValue
import no.pradhan.agentview.nativeapp.net.decodeOrKeep
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.net.sharedHttp
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit

private const val KEPT_KEY = "keptAnswers"
private const val FIRST_RETRY_MS = 60_000L
private const val LAST_RETRY_MS = 15 * 60_000L

// Android ends a receiver that takes much longer.
private const val CALL_TIMEOUT_S = 15L
internal val quickHttp by lazy { sharedHttp.newBuilder().callTimeout(CALL_TIMEOUT_S, TimeUnit.SECONDS).build() }

internal const val JUST_STOP = "Nothing, just stop"
private const val DENIED = "Denied. What should it do instead?"

// An answer given in a notification, until the Mac that asked has it. `op` is the button and `text` what it says.
@Serializable
data class KeptAnswer(
    val key: String,
    val notice: Notice,
    val op: String,
    val text: String,
    val at: Long,
    // When a press on Retry did not reach its Mac either.
    val tried: Long = 0
) {
    val said
        get() = when (op) {
            NoticeOp.ALLOW -> "Allow"
            NoticeOp.DENY -> "Deny"
            NoticeOp.STOP -> JUST_STOP
            NoticeOp.STOP_REPLIES -> "Stop"
            else -> text
        }

    // Given after Deny: the request itself is answered.
    val instead get() = op == NoticeOp.WORDS || op == NoticeOp.STOP
}

// The wait doubles, as each try comes when the newest answer is twice as old.
fun retryAfter(newest: Long, now: Long) = (now - newest).coerceIn(FIRST_RETRY_MS, LAST_RETRY_MS)

// Sends the answers given in notifications, each only to the Mac that asked. One whose Mac is away is kept, also when
// Android stops the app, and tried again by an alarm, on each connect and by Retry.
class KeptAnswers(private val app: Application) {
    private val kv = PrefsKeyValue(app.getSharedPreferences("agentview", Context.MODE_PRIVATE))
    private val list = ListSerializer(KeptAnswer.serializer())
    private val notifier by lazy { Notifier(app) }
    private val chats get() = waitingOf(app)

    // On their way for the first time: not said to be kept yet.
    private val going = ConcurrentHashMap.newKeySet<String>()

    // One at a time for each Mac, so none is sent twice.
    private val sending = ConcurrentHashMap<String, Mutex>()

    @Synchronized fun all(): List<KeptAnswer> = kv.decodeOrKeep(KEPT_KEY, list, emptyList())

    private val kept by lazy { MutableStateFlow(all()) }
    val now: StateFlow<List<KeptAnswer>> get() = kept

    // The answers whose Mac is away. A stop of Mordin's replies is about no chat.
    fun waiting() = all().filter { it.key !in going && it.op != NoticeOp.STOP_REPLIES }

    @Synchronized private fun save(next: List<KeptAnswer>) {
        kv.put(KEPT_KEY, protocolJson.encodeToString(list, next))
        kept.value = next
    }

    @Synchronized private fun add(a: KeptAnswer) = save(all() + a)

    @Synchronized private fun drop(key: String): KeptAnswer? {
        val (gone, left) = all().partition { it.key == key }
        if (gone.isNotEmpty()) save(left)
        return gone.firstOrNull()
    }

    private fun has(a: KeptAnswer) = all().any { it.key == a.key }

    suspend fun answer(n: Notice, op: String, text: String) {
        val a = KeptAnswer(UUID.randomUUID().toString(), n, op, text, System.currentTimeMillis())
        going += a.key
        add(a)
        arm()
        val reached = deliver(a, { done(a, it) })
        going -= a.key
        if (!reached && n.waits.isEmpty()) notifier.dismiss(noticeId(n))
        if (reached) chats.show() else chats.kept(n)
        arm()
    }

    // It arrived, or its Mac would not have it.
    private fun done(a: KeptAnswer, result: ActionResult) {
        val n = a.notice
        when {
            a.op == NoticeOp.STOP_REPLIES -> notifier.stopped(a, result)
            n.waits.isEmpty() -> notifier.answered(a, result)
            // Words in the chat would not reach the agent of a build's task, and one that was kept comes too late.
            result == ActionResult.Sent && a.op == NoticeOp.DENY && a.key in going && !n.ofTask ->
                chats.done(n, DENIED, offer = Offer.Instead)
            result == ActionResult.Sent -> chats.done(n)
            result is ActionResult.Late ->
                if (a.key !in going && a.arrivedAs(result.how)) {
                    chats.done(n)
                } else {
                    chats.done(n, ANSWERED, answeredBy(result.how))
                }
            else -> {
                val again = if (a.instead) Offer.Instead else Offer.Answers
                chats.notSent(n, notifier.why(result), quoted(a.said), again)
            }
        }
    }

    // Turns `key` of the Slack replies off on the Mac at `origin`. While that Mac is away the page says that it waits.
    suspend fun stopReplies(origin: String, key: String): ActionResult {
        val n = Notice(NoticeKind.Failed, "", "Stop replying in Slack", "", origin = origin)
        val a = KeptAnswer(UUID.randomUUID().toString(), n, NoticeOp.STOP_REPLIES, key, System.currentTimeMillis())
        add(a)
        arm()
        var result: ActionResult = ActionResult.Failed("The stop waits", away = true)
        deliver(a, { result = it })
        arm()
        return result
    }

    private fun isStop(a: KeptAnswer, origin: String, key: String) =
        a.op == NoticeOp.STOP_REPLIES && a.notice.origin == origin && a.text == key

    // False when none waited, so it may have arrived.
    fun takeBackStop(origin: String, key: String): Boolean {
        val gone = all().filter { isStop(it, origin, key) }.mapNotNull { drop(it.key) }
        arm()
        return gone.isNotEmpty()
    }

    // `pressed` is the one whose Retry was tapped, which says so when its Mac is still away.
    suspend fun sendAll(pressed: String = "") {
        coroutineScope {
            all().groupBy { it.notice.origin }.values.forEach { own ->
                launch {
                    val reached = own.all { a -> deliver(a, { done(a, it) }) }
                    val waits = own.firstOrNull { it.key == pressed }
                    if (!reached && waits != null) tried(waits.key)
                }
            }
        }
        chats.show()
        arm()
    }

    @Synchronized private fun tried(key: String) =
        save(all().map { if (it.key == key) it.copy(tried = System.currentTimeMillis()) else it })

    // The question is back with its buttons. After Deny there is none.
    fun takeBack(key: String) {
        val a = drop(key) ?: return
        when {
            a.notice.waits.isEmpty() -> notifier.post(a.notice, silent = true)
            !a.instead -> chats.back(a.notice)
        }
        chats.show()
        arm()
    }

    // False when the Mac is away. One taken back meanwhile is not sent.
    private suspend fun deliver(a: KeptAnswer, onDone: (ActionResult) -> Unit): Boolean =
        sending.getOrPut(a.notice.origin) { Mutex() }.withLock {
            if (!has(a)) return true
            val result = send(a)
            val away = result is ActionResult.Failed && result.away
            if (!away) {
                drop(a.key)
                onDone(result)
            }
            !away
        }

    private suspend fun send(a: KeptAnswer): ActionResult {
        val n = a.notice
        val api = Api({ n.origin }, quickHttp)
        return when {
            a.op == NoticeOp.STOP_REPLIES -> stopReplies(api, AppState.readOnly, a.text)
            n.build != null -> {
                val own = a.op == NoticeOp.REPLY
                val result = answerBuild(BuildApi(api), AppState.readOnly, n.chatId, n.build, a.text, own)
                if (result !is ActionResult.Late) return result
                ActionResult.Late(api.howAnswered(n.waits))
            }
            else -> {
                val request = n.permissionId.ifEmpty { n.questionId }
                runNoticeAction(api, AppState.readOnly, a.op, n.chatId, a.text, request) { a.key }
            }
        }
    }

    // The next try, or none when nothing waits.
    fun arm() {
        val alarms = app.getSystemService(AlarmManager::class.java) ?: return
        val intent = Intent(NoticeOp.KEPT_DUE).setClass(app, NoticeReceiver::class.java)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val due = PendingIntent.getBroadcast(app, 0, intent, flags)
        val newest = all().maxOfOrNull { it.at } ?: return alarms.cancel(due)
        val at = SystemClock.elapsedRealtime() + retryAfter(newest, System.currentTimeMillis())
        alarms.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, due)
    }
}

private var current: Pair<Context, KeptAnswers>? = null

// One per process, so an answer is not sent twice at the same time.
@Synchronized fun keptOf(context: Context): KeptAnswers {
    val app = context.applicationContext as Application
    current?.let { (of, kept) -> if (of === app) return kept }
    return KeptAnswers(app).also { current = app to it }
}
