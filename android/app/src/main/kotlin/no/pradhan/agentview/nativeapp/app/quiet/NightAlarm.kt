@file:Suppress("MatchingDeclarationName")

package no.pradhan.agentview.nativeapp.app.quiet

import android.app.AlarmManager
import android.app.Application
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import no.pradhan.agentview.nativeapp.NoticeReceiver
import no.pradhan.agentview.nativeapp.app.NoticeOp
import no.pradhan.agentview.nativeapp.app.Notifier
import no.pradhan.agentview.nativeapp.app.waiting.waitingOf

// Android can have stopped the app by the time the night begins or ends.
object NightAlarm {
    fun arm(app: Application) {
        val alarms = app.getSystemService(AlarmManager::class.java) ?: return
        val intent = Intent(NoticeOp.NIGHT).setClass(app, NoticeReceiver::class.java)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val due = PendingIntent.getBroadcast(app, 0, intent, flags)
        val at = nextTurn(quietOf(app).now.value, System.currentTimeMillis()) ?: return alarms.cancel(due)
        // Any other alarm can come an hour late.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms()) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, due)
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, due)
        }
    }
}

// The night began or ended, or its hours changed. In the night the older notifications go.
fun nightTurned(app: Application) {
    if (atNight(quietOf(app).now.value, System.currentTimeMillis())) Notifier(app).nightFalls()
    waitingOf(app).show()
    NightAlarm.arm(app)
}
