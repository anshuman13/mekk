package no.pradhan.agentview.nativeapp.app

import android.Manifest
import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.RemoteInput
import androidx.core.content.ContextCompat
import kotlinx.serialization.encodeToString
import no.pradhan.agentview.nativeapp.MainActivity
import no.pradhan.agentview.nativeapp.NoticeReceiver
import no.pradhan.agentview.nativeapp.R
import no.pradhan.agentview.nativeapp.app.hub.RunningNote
import no.pradhan.agentview.nativeapp.app.hub.answer
import no.pradhan.agentview.nativeapp.app.hub.notify
import no.pradhan.agentview.nativeapp.app.hub.permission
import no.pradhan.agentview.nativeapp.app.quiet.atNight
import no.pradhan.agentview.nativeapp.app.quiet.quietOf
import no.pradhan.agentview.nativeapp.app.waiting.MORNING_PLACE
import no.pradhan.agentview.nativeapp.app.waiting.Offer
import no.pradhan.agentview.nativeapp.app.waiting.Place
import no.pradhan.agentview.nativeapp.app.waiting.Said
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.net.protocolJson

// The silent list of waiting chats of older versions.
private const val OLD_LIST_CHANNEL = "needs"
private const val RUNNING_CHANNEL = "running"
private const val ALARM_ID = "alarm"
private const val PAUSED_ID = 2
private const val OFF_KEY = "noticesOff"
private const val JOINED_KEY = "noticesJoined"
const val RUNNING_TIMEOUT_MS = 30 * 60_000L
internal fun quoted(text: String) = "\u201C$text\u201D"

const val EXTRA_CHAT = "chat"
const val EXTRA_NOTICE_ID = "noticeId"
const val EXTRA_CHANNEL = "channel"
const val EXTRA_READONLY = "readonly"
const val EXTRA_ANSWER = "answer"
private const val MAX_ACTIONS = 3
const val KEY_REPLY = "reply"
const val EXTRA_ORIGIN = "origin"
const val EXTRA_LINK = "link"
const val EXTRA_URL = "url"

// The Notice a button answers, as JSON.
const val EXTRA_NOTICE = "notice"

// The muted chats with the ones in their rows.
const val MUTED_ALL_KEY = "mutedAll"

private const val MORDIN_TAG = "mordin"

// The two notifications of app/waiting, and what one of them shows now.
private const val WAITS_TAG = "waits"
private const val MORNING_TAG = "morning"
private const val SHOWS = "shows"

// Notification.FLAG_LIFETIME_EXTENDED_BY_DIRECT_REPLY, which the SDK hides.
private const val REPLIED = 1 shl 16

// Shorter, and the timeout can come before Android has replaced the notification.
private const val REPLIED_MS = 500L

// Every channel a kind has or had.
private val CHANNELS = NoticeKind.entries.map { it.channel }.toSet() + RUN_CHANNELS

// The notifications: what ended, the chats that run and the two about chats that wait for you.
class Notifier(private val app: Application) {
    private val manager = NotificationManagerCompat.from(app)

    private val prefs = app.getSharedPreferences("agentview", 0)

    init {
        joinRuns()
        val off = noticesOff()
        NoticeKind.entries.filter { it.channel !in off }.forEach(::create)
        manager.deleteNotificationChannel(OLD_LIST_CHANNEL)
        manager.createNotificationChannel(
            NotificationChannel(
                RUNNING_CHANNEL,
                "Running chats",
                NotificationManager.IMPORTANCE_LOW
            ).apply { setSound(null, null) }
        )
    }

    private fun create(k: NoticeKind) {
        val importance = if (k == NoticeKind.Approval) {
            NotificationManager.IMPORTANCE_HIGH
        } else {
            NotificationManager.IMPORTANCE_DEFAULT
        }
        manager.createNotificationChannel(NotificationChannel(k.channel, k.label, importance))
    }

    // Once, when builds and routines lose the channels they had: a kind is on when any of its channels was. One the
    // user blocked in Android stays blocked, because only they can undo that.
    private fun joinRuns() {
        if (prefs.getBoolean(JOINED_KEY, false)) return
        val off = noticesOff()
        val blocked = CHANNELS.filter {
            manager.getNotificationChannel(it)?.importance == NotificationManager.IMPORTANCE_NONE
        }
        val on = kindsOf(CHANNELS - off - blocked.toSet())
        val now = (NoticeKind.entries - on).map { it.channel }.toSet()
        prefs.edit().putStringSet(OFF_KEY, now).putBoolean(JOINED_KEY, true).apply()
        RUN_CHANNELS.forEach { manager.deleteNotificationChannel(it) }
    }

    // The kinds switched off in Settings: they have no channel, so they stay away when the next start makes the others.
    // The one switch of older versions (notify) counts as all of them.
    private fun noticesOff(): Set<String> {
        if (!prefs.getBoolean("notify", true)) {
            val all = CHANNELS
            prefs.edit().putStringSet(OFF_KEY, all).remove("notify").apply()
        }
        return prefs.getStringSet(OFF_KEY, null)?.toSet().orEmpty()
    }

    // The kinds Android would show now. The channel is the only on or off there is.
    fun kindsOn(): Set<NoticeKind> = if (granted()) kindsSet() else emptySet()

    // The kinds that are on by themselves, also while Android shows nothing of the app.
    fun kindsSet(): Set<NoticeKind> = NoticeKind.entries.filter(::channelOn).toSet()

    private fun channelOn(k: NoticeKind): Boolean {
        val channel = manager.getNotificationChannel(k.channel) ?: return false
        return channel.importance != NotificationManager.IMPORTANCE_NONE
    }

    // The kinds only Android's own page can turn on.
    fun kindsBlocked(): Set<NoticeKind> =
        NoticeKind.entries.filter { manager.getNotificationChannel(it.channel) != null && !channelOn(it) }.toSet()

    // Off removes the channel, on brings it back with the sound the user gave it. False when the user blocked it in
    // Android's settings: only they can turn it on again, there.
    fun turn(k: NoticeKind, on: Boolean): Boolean {
        val off = noticesOff()
        prefs.edit().putStringSet(OFF_KEY, if (on) off - k.channel else off + k.channel).apply()
        if (on) create(k) else manager.deleteNotificationChannel(k.channel)
        return channelOn(k) == on
    }

    fun granted(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return manager.areNotificationsEnabled()
        val state = ContextCompat.checkSelfPermission(app, Manifest.permission.POST_NOTIFICATIONS)
        return state == PackageManager.PERMISSION_GRANTED
    }

    private fun builder(channel: String) = NotificationCompat.Builder(app, channel)
        .setSmallIcon(R.drawable.ic_notify)
        .setColor(ContextCompat.getColor(app, R.color.notify))

    private fun open(link: String, code: Int): PendingIntent {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(link), app, MainActivity::class.java)
        return PendingIntent.getActivity(
            app,
            code,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
    }

    private fun action(
        op: String,
        chat: String,
        id: Int,
        channel: String,
        label: String,
        reply: Boolean = false,
        answer: String = "",
        origin: String = "",
        link: String = chatLink(chat),
        url: String = "",
        notice: Notice? = null
    ): NotificationCompat.Action {
        val intent = Intent(op).setClass(app, NoticeReceiver::class.java)
            .putExtra(
                EXTRA_ANSWER,
                answer
            ).putExtra(
                EXTRA_CHAT,
                chat
            ).putExtra(
                EXTRA_NOTICE_ID,
                id
            ).putExtra(
                EXTRA_CHANNEL,
                channel
            ).putExtra(EXTRA_READONLY, AppState.readOnly)
            .putExtra(EXTRA_ORIGIN, origin).putExtra(EXTRA_LINK, link).putExtra(EXTRA_URL, url)
        if (notice != null) intent.putExtra(EXTRA_NOTICE, protocolJson.encodeToString(notice))
        val mutability = if (reply) PendingIntent.FLAG_MUTABLE else PendingIntent.FLAG_IMMUTABLE
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or mutability
        val builder = NotificationCompat.Action.Builder(
            0,
            label,
            PendingIntent.getBroadcast(app, (op + id + answer + url).hashCode(), intent, flags)
        )
        val hint = if (op == NoticeOp.WORDS) "Your answer" else "Reply"
        if (reply) builder.addRemoteInput(RemoteInput.Builder(KEY_REPLY).setLabel(hint).build())
        return builder.build()
    }

    private fun Notice.tap() = link.ifEmpty { chatLink(chatId) }

    private fun Notice.button(op: String, label: String, answer: String = "", url: String = "") =
        action(
            op,
            chatId,
            noticeId(this),
            kind.channel,
            label,
            reply = op == NoticeOp.REPLY || op == NoticeOp.WORDS,
            answer = answer,
            origin = origin,
            link = tap(),
            url = url,
            notice = this
        )

    private fun opens(n: Notice) = NotificationCompat.Action.Builder(0, "Open", open(n.tap(), noticeId(n))).build()

    private fun buttons(n: Notice): List<NotificationCompat.Action> {
        val build = n.build
        val asked = when {
            // What does not show whole, or can't be undone, is read in its chat first.
            n.ask == NoticeAsk.Permission ->
                listOf(n.button(NoticeOp.DENY, "Deny"), if (n.allow) n.button(NoticeOp.ALLOW, "Allow") else opens(n))
            build != null -> {
                val own = !build.check && n.origin.isNotEmpty()
                n.options.zip(build.answers) { label, a -> n.button(NoticeOp.BUILD, label, answer = a.text) }
                    .withReply(n, own)
            }
            n.ask == NoticeAsk.Question ->
                buttonLabels(n.options).zip(n.options) { label, a -> n.button(NoticeOp.ANSWER, label, answer = a) }
                    .withReply(n, own = true)
            else -> emptyList<NotificationCompat.Action>().withReply(n, n.kind == NoticeKind.Finished && !n.run)
        }
        val all = asked + n.calls.map { n.callButton(it) }
        return if (all.isEmpty() && n.waits.isNotEmpty()) listOf(opens(n)) else all
    }

    private fun List<NotificationCompat.Action>.withReply(n: Notice, own: Boolean) =
        if (own && size < MAX_ACTIONS) this + n.button(NoticeOp.REPLY, "Reply") else this

    private fun Notice.callButton(call: NoticeCall) =
        if (call.opens) opener(call) else button(NoticeOp.CALL, call.label, url = call.url)

    private fun opener(call: NoticeCall): NotificationCompat.Action {
        val view = Intent(Intent.ACTION_VIEW, Uri.parse(call.url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val tap = PendingIntent.getActivity(app, call.url.hashCode(), view, flags)
        return NotificationCompat.Action.Builder(0, call.label, tap).build()
    }

    @android.annotation.SuppressLint("MissingPermission")
    fun post(n: Notice, silent: Boolean = false) {
        if (!granted()) return
        val id = noticeId(n)
        val builder = builder(n.kind.channel)
            .setContentTitle(n.title)
            .setContentText(n.body)
            .setContentIntent(open(n.tap(), id))
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
        if (n.at > 0) builder.setWhen(n.at).setShowWhen(true)
        if (silent) builder.setSilent(true).setPriority(NotificationCompat.PRIORITY_LOW)
        n.about().takeIf { it.isNotEmpty() }?.let(builder::setSubText)
        if (n.detail.isNotEmpty()) builder.setStyle(NotificationCompat.BigTextStyle().bigText(n.detail))
        buttons(n).forEach(builder::addAction)
        manager.notify(if (n.mordin) MORDIN_TAG else null, id, builder.build())
    }

    // The answer to a notification went out, or never will.
    fun answered(a: KeptAnswer, result: ActionResult) = a.notice.run {
        settle(noticeId(this), kind.channel, tap(), result, about(), a.said)
    }

    // A stop of Mordin's Slack replies arrived, or its Mac would not have it.
    @android.annotation.SuppressLint("MissingPermission")
    fun stopped(a: KeptAnswer, result: ActionResult) {
        val id = a.key.hashCode()
        val n = a.notice
        if (result != ActionResult.Sent) return settle(id, n.kind.channel, n.tap(), result, n.about(), a.said)
        if (!granted() || AppState.foreground) return
        val text = "Mordin sends no more replies in Slack."
        val builder = builder(n.kind.channel)
            .setContentTitle("Replying is stopped")
            .setContentText(text)
            .setSubText(n.about())
            .setContentIntent(open(n.tap(), id))
            .setSilent(true)
            .setAutoCancel(true)
        manager.notify(id, builder.build())
    }

    // After an action: the notification goes away, or shows why nothing was sent and the words that were not.
    @android.annotation.SuppressLint("MissingPermission")
    fun settle(
        id: Int,
        channel: String,
        link: String,
        result: ActionResult,
        about: String = "",
        said: String = ""
    ) {
        if (result == ActionResult.Sent) return dismiss(id)
        if (!granted()) return
        val builder = builder(channel)
            .setContentTitle(why(result))
            .setContentIntent(open(link, id))
            .setAutoCancel(true)
        if (about.isNotEmpty()) builder.setSubText(about)
        if (said.isNotEmpty()) {
            builder.setContentText(quoted(said)).setStyle(NotificationCompat.BigTextStyle().bigText(quoted(said)))
        }
        manager.notify(id, builder.build())
    }

    // Since Android 15 a notification you typed a reply in ignores cancel until it is posted again. The timeout then
    // removes it.
    @android.annotation.SuppressLint("MissingPermission")
    fun dismiss(id: Int, tag: String? = null) {
        val replied = manager.activeNotifications.firstOrNull {
            it.id == id && it.tag == tag && it.notification.flags and REPLIED != 0
        }
        if (replied == null || !granted()) return manager.cancel(tag, id)
        val again = NotificationCompat.Builder(app, replied.notification).setSilent(true).setTimeoutAfter(REPLIED_MS)
        manager.notify(tag, id, again.build())
    }

    fun why(result: ActionResult) = when (result) {
        is ActionResult.Failed -> result.text
        is ActionResult.Late -> ANSWERED
        else -> READ_ONLY_SENT
    }

    // The same for a button of Mordin's. A failure keeps the title and the buttons, so it can be tried again.
    @android.annotation.SuppressLint("MissingPermission")
    fun settleCall(id: Int, channel: String, link: String, result: ActionResult) {
        val shown = manager.activeNotifications.filter { it.id == id }
        if (result == ActionResult.Sent) return shown.forEach { manager.cancel(it.tag, id) }
        val was = shown.firstOrNull()
        if (was == null || !granted()) return settle(id, channel, link, result)
        val builder = NotificationCompat.Builder(app, was.notification)
            .setContentText(why(result))
            .setStyle(NotificationCompat.BigTextStyle().bigText(why(result)))
            .setOnlyAlertOnce(true)
        manager.notify(was.tag, id, builder.build())
    }

    // The Set alarm notification of a phone_alarm that arrived with the app in the background; a tap fires the alarm
    // intent.
    @android.annotation.SuppressLint("MissingPermission")
    fun alarm(id: String, time: String, label: String, intent: Intent) {
        if (!granted()) return
        val id = (ALARM_ID + id).hashCode()
        val tap = PendingIntent.getActivity(
            app,
            id,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val builder = builder(NoticeKind.Approval.channel)
            .setContentTitle("Set alarm $time")
            .setContentIntent(tap)
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
        if (label.isNotEmpty()) builder.setContentText(label)
        manager.notify(id, builder.build())
    }

    // The night begins: all of them go but an alarm to set, and the chats that run leave the lock screen.
    @android.annotation.SuppressLint("MissingPermission")
    fun nightFalls() = manager.activeNotifications.forEach {
        val n = it.notification
        when {
            n.category == NotificationCompat.CATEGORY_REMINDER -> Unit
            n.channelId != RUNNING_CHANNEL -> dismiss(it.id, it.tag)
            granted() -> {
                val hidden = NotificationCompat.Builder(app, n).setVisibility(NotificationCompat.VISIBILITY_SECRET)
                manager.notify(it.tag, it.id, hidden.setSilent(true).build())
            }
        }
    }

    // Whether the lock screen shows it.
    private fun visibility() = if (atNight(quietOf(app).now.value, System.currentTimeMillis())) {
        NotificationCompat.VISIBILITY_SECRET
    } else {
        NotificationCompat.VISIBILITY_PRIVATE
    }

    // When the app opens. Mordin's stay, so a reminder keeps its buttons, and so do the two about
    // waiting chats and the message of the morning.
    fun clearChats() = manager.activeNotifications.filter {
        it.tag !in setOf(MORDIN_TAG, WAITS_TAG, MORNING_TAG) &&
            !(it.notification.channelId == RUNNING_CHANNEL && it.isOngoing)
    }.forEach {
        manager.cancel(
            it.id
        )
    }

    private fun runningId(chat: String) = (RUNNING_CHANNEL + chat).hashCode()

    // One ongoing, silent notification per running chat: title, status, elapsed time and Stop.
    // Stop answers under its own id, so a failed one does not replace the notification.
    @android.annotation.SuppressLint("MissingPermission")
    fun running(notes: List<RunningNote>, origin: String) {
        val active = if (granted()) notes else emptyList()
        val keep = active.map { runningId(it.chatId) }.toSet()
        manager.activeNotifications.filter {
            it.notification.channelId == RUNNING_CHANNEL && it.isOngoing && it.id !in keep
        }.forEach {
            manager.cancel(
                it.id
            )
        }
        active.forEach { n ->
            val id = runningId(n.chatId)
            val builder = builder(RUNNING_CHANNEL)
                .setContentTitle(n.title)
                .setContentText(n.text)
                .setWhen(n.since)
                .setUsesChronometer(true)
                .setOngoing(true)
                .setTimeoutAfter(RUNNING_TIMEOUT_MS)
                .setOnlyAlertOnce(true)
                .setSilent(true)
                .setVisibility(visibility())
                .setCategory(NotificationCompat.CATEGORY_PROGRESS)
                .setContentIntent(open(chatLink(n.chatId), id))
            if (!AppState.readOnly) {
                builder.addAction(action(NoticeOp.STOP, n.chatId, id + 1, RUNNING_CHANNEL, "Stop", origin = origin))
            }
            manager.notify(id, builder.build())
        }
    }

    // AND-11: one quiet notice while the background stream has been down too long to deliver notifications.
    @android.annotation.SuppressLint("MissingPermission")
    fun paused(show: Boolean) {
        if (!show || !granted()) return manager.cancel(PAUSED_ID)
        val builder = builder(RUNNING_CHANNEL)
            .setContentTitle("Notifications paused: not connected to Mekk")
            .setSilent(true)
            .setVisibility(visibility())
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_STATUS)
            .setContentIntent(open(SESSIONS_LINK, PAUSED_ID))
        manager.notify(PAUSED_ID, builder.build())
    }

    // One of the two notifications about waiting chats, or none in its place. It is posted again only when it shows
    // something else, so an answer you are typing stays.
    @android.annotation.SuppressLint("MissingPermission")
    fun place(id: Int, p: Place?, loud: Boolean) {
        if (p == null || NoticeKind.Approval !in kindsOn()) return dismiss(id, WAITS_TAG)
        val shows = p.toString()
        val there = manager.activeNotifications.firstOrNull { it.id == id && it.tag == WAITS_TAG }?.notification
        val same = there?.extras?.getString(SHOWS) == shows && there.flags and REPLIED == 0
        if (same && !loud) return
        val said = listOf(p.text, p.detail).filter { it.isNotEmpty() }.joinToString("\n")
        val builder = builder(NoticeKind.Approval.channel)
            .setContentTitle(p.title)
            .setContentText(p.text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(said))
            .setContentIntent(open(p.notice?.tap() ?: SESSIONS_LINK, id))
            .setDeleteIntent(swiped(id, p.asks))
            .setAutoCancel(false)
            .setNumber(p.count)
            .setWhen(p.at)
            .setShowWhen(p.notice != null)
            .setSilent(!loud)
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
            .addExtras(Bundle().apply { putString(SHOWS, shows) })
        if (p.until > 0) builder.setTimeoutAfter(maxOf(1, p.until - System.currentTimeMillis()))
        p.notice?.let { offers(p, it) }?.forEach(builder::addAction)
        manager.notify(WAITS_TAG, id, builder.build())
    }

    // It always rings, also while Needs you is off, then as another kind. False when Android shows none.
    @android.annotation.SuppressLint("MissingPermission")
    fun morning(said: Said): Boolean {
        val kind = kindsOn().minOrNull() ?: return false
        val go = open(viewLink("go"), MORNING_PLACE)
        val builder = builder(kind.channel)
            .setContentTitle(said.title)
            .setContentText(said.text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(said.text))
            .setContentIntent(go)
            .setDeleteIntent(swiped(MORNING_PLACE, emptyList()))
            .setAutoCancel(true)
            .setWhen(said.at)
            .setShowWhen(true)
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
            .addAction(NotificationCompat.Action.Builder(0, "Go through it", go).build())
        manager.notify(MORNING_TAG, MORNING_PLACE, builder.build())
        return true
    }

    fun morningOver() = manager.cancel(MORNING_TAG, MORNING_PLACE)

    private fun offers(p: Place, n: Notice) = when (p.offer) {
        Offer.Answers -> buttons(n)
        Offer.Instead -> listOf(n.button(NoticeOp.WORDS, "Reply"), n.button(NoticeOp.STOP, JUST_STOP))
        Offer.Kept -> listOf(NoticeOp.KEPT_RETRY to "Retry", NoticeOp.KEPT_BACK to "Take it back").map { (op, label) ->
            action(op, n.chatId, p.key.hashCode(), n.kind.channel, label, answer = p.key)
        }
        Offer.Nothing -> emptyList()
    }

    private fun swiped(id: Int, asks: List<String>): PendingIntent {
        val intent = Intent(NoticeOp.SWIPED).setClass(app, NoticeReceiver::class.java)
            .putExtra(EXTRA_NOTICE_ID, id).putExtra(EXTRA_ANSWER, asks.joinToString("\n"))
        val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        return PendingIntent.getBroadcast(app, id, intent, flags)
    }
}
