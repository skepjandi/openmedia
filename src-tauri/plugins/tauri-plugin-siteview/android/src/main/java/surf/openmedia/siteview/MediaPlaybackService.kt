package surf.openmedia.siteview

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.IBinder
import androidx.core.app.ServiceCompat

/** What the background media service needs to know about one page. */
internal data class MediaServicePage(
    val session: String,
    val scope: String,
    val playing: Boolean,
    val blocked: Boolean,
    val pausedByControl: Boolean = false,
)

/**
 * The page the background media service is for: the one the reader paused from the system's own
 * control, else the first audible one, whose site may keep playing, while the app is away. None
 * while the app is in the foreground — the activity itself then keeps the process alive — but
 * the service is started a moment early anyway, as soon as such a page becomes audible (see
 * [SiteViewPlugin.refreshMediaService]), because Android 12 forbids starting one from the
 * background.
 */
internal fun mediaServicePage(
    appForeground: Boolean,
    keepPlayingSites: Set<String>,
    pages: List<MediaServicePage>,
): MediaServicePage? {
    if (appForeground) return null
    val forService = { page: MediaServicePage -> !page.blocked && page.scope in keepPlayingSites }
    return pages.firstOrNull { forService(it) && it.pausedByControl }
        ?: pages.firstOrNull { forService(it) && it.playing }
}

/**
 * Keeps the process of the app alive while a page whose site may keep playing is audible with
 * the app in the background, and gives the system (notification, lock screen, a headset) the
 * pause and play control for it. The plugin owns the decision of when this runs; every pause and
 * play is handed back to it, so no second way to pause a page comes to exist. Refused
 * notifications leave the service running, just unseen: a media foreground service is allowed
 * without one.
 */
class MediaPlaybackService : Service() {
    private var mediaSession: MediaSession? = null
    private var session: String? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val id = intent?.getStringExtra(EXTRA_SESSION)
        if (id == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        session = id
        if (ACTION_CONTROL == intent.action) {
            controlMedia?.invoke(id, intent.getBooleanExtra(EXTRA_PLAY, false))
        } else {
            startForegroundCompat(
                notification(id, intent.getStringExtra(EXTRA_TITLE) ?: id, intent.getBooleanExtra(EXTRA_PAUSED, false))
            )
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        mediaSession?.release()
        mediaSession = null
        super.onDestroy()
    }

    private fun startForegroundCompat(notification: Notification) {
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
        } else {
            0
        }
        ServiceCompat.startForeground(this, NOTIFICATION_ID, notification, type)
    }

    private fun notification(id: String, title: String, paused: Boolean): Notification {
        val manager = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            manager.createNotificationChannel(
                NotificationChannel(
                    CHANNEL_ID,
                    CHANNEL_NAME,
                    NotificationManager.IMPORTANCE_LOW,
                )
            )
        }
        val control = PendingIntent.getService(
            this,
            id.hashCode(),
            Intent(this, MediaPlaybackService::class.java)
                .setAction(ACTION_CONTROL)
                .putExtra(EXTRA_SESSION, id)
                .putExtra(EXTRA_PLAY, !paused),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        setUpMediaSession(paused)
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, CHANNEL_ID)
        } else {
            @Suppress("DEPRECATION") Notification.Builder(this)
        }
        return builder
            .setContentTitle(title)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setOngoing(true)
            .addAction(
                Notification.Action.Builder(
                    Icon.createWithResource(
                        this,
                        if (paused) android.R.drawable.ic_media_play else android.R.drawable.ic_media_pause,
                    ),
                    if (paused) PLAY_LABEL else PAUSE_LABEL,
                    control,
                ).build()
            )
            .setStyle(
                Notification.MediaStyle()
                    .setMediaSession(mediaSession?.sessionToken)
                    .setShowActionsInCompactView(0)
            )
            .build()
    }

    /**
     * The system's own media control surface: a headset or the lock screen pause or play the
     * page, through the same hand-off the notification's button uses, and the state says which
     * of the two the system offers.
     */
    private fun setUpMediaSession(paused: Boolean) {
        if (mediaSession == null) {
            val created = MediaSession(this, MEDIA_TAG)
            created.setCallback(
                object : MediaSession.Callback() {
                    override fun onPlay() {
                        val id = session ?: return
                        controlMedia?.invoke(id, true)
                    }

                    override fun onPause() {
                        val id = session ?: return
                        controlMedia?.invoke(id, false)
                    }
                }
            )
            created.setActive(true)
            mediaSession = created
        }
        mediaSession?.setPlaybackState(
            PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY_PAUSE)
                .setState(
                    if (paused) PlaybackState.STATE_PAUSED else PlaybackState.STATE_PLAYING,
                    PlaybackState.PLAYBACK_POSITION_UNKNOWN,
                    if (paused) 0f else 1f,
                )
                .build()
        )
    }

    companion object {
        /**
         * The plugin's hand-off for every pause and play the system offers: the named session's
         * media, played or paused with the same scripts the hold uses. The service runs on the
         * main thread of the same process, so this needs no other thread care.
         */
        @Volatile var controlMedia: ((session: String, play: Boolean) -> Unit)? = null

        internal const val EXTRA_SESSION = "openmedia.media.session"
        internal const val EXTRA_TITLE = "openmedia.media.title"
        internal const val EXTRA_PAUSED = "openmedia.media.paused"
        private const val EXTRA_PLAY = "openmedia.media.play"
        private const val ACTION_CONTROL = "surf.openmedia.siteview.media.control"
        private const val CHANNEL_ID = "openmedia-media"
        private const val CHANNEL_NAME = "Playing in the background"
        private const val NOTIFICATION_ID = 1
        private const val MEDIA_TAG = "openmedia"
        private const val PLAY_LABEL = "Play"
        private const val PAUSE_LABEL = "Pause"
    }
}
