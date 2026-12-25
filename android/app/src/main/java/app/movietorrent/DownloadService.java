package app.movietorrent;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.IBinder;
import android.os.PowerManager;
import android.util.Log;

import androidx.core.app.NotificationCompat;
import androidx.core.app.ServiceCompat;
import androidx.core.content.ContextCompat;

/**
 * Giữ tiến trình (và CPU) sống khi đang tải mà app bị ẩn. Việc tải do engine Rust làm; service
 * này chỉ hiện thông báo. Mọi hàm đều chạy trên luồng chính.
 */
public class DownloadService extends Service {
    private static final String TAG = "MovieTorrent";
    private static final String CHANNEL = "downloads";
    private static final int NOTIFICATION_ID = 1;

    private static DownloadService instance;
    private static boolean wanted;
    private static String text = "";
    private static int percent;

    private PowerManager.WakeLock wakeLock;

    /** Rust gọi lại mỗi 2 giây khi đang tải và một lần khi hết việc. */
    static void update(Context context, boolean active, String newText, int newPercent) {
        wanted = active;
        text = newText;
        percent = newPercent;
        if (!active) {
            if (instance != null) {
                instance.stopSelf();
            }
        } else if (instance != null) {
            context.getSystemService(NotificationManager.class).notify(NOTIFICATION_ID, instance.buildNotification());
        } else {
            try {
                ContextCompat.startForegroundService(context, new Intent(context, DownloadService.class));
            } catch (IllegalStateException e) {
                // Android 12+ không cho khởi động khi app đang ở nền; sẽ thử lại ở lần gọi sau.
                Log.w(TAG, "Chưa khởi động được service", e);
            }
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        getSystemService(NotificationManager.class).createNotificationChannel(new NotificationChannel(
                CHANNEL, getString(R.string.channel_downloads), NotificationManager.IMPORTANCE_LOW));
        wakeLock = getSystemService(PowerManager.class)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "MovieTorrent:download");
        wakeLock.acquire();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        ServiceCompat.startForeground(
                this, NOTIFICATION_ID, buildNotification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        instance = this;
        if (!wanted) {
            // Tải xong trước khi service kịp chạy.
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        instance = null;
        wakeLock.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private Notification buildNotification() {
        PendingIntent open = PendingIntent.getActivity(
                this, 0, new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE);
        return new NotificationCompat.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_download)
                .setContentTitle(getString(R.string.downloading))
                .setContentText(text)
                .setProgress(100, percent, false)
                .setContentIntent(open)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .build();
    }
}
