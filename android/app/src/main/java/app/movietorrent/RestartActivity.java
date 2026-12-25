package app.movietorrent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.os.Process;

/**
 * Mở lại app trong tiến trình mới. Chạy ở tiến trình riêng (xem manifest) để sống sót khi tiến
 * trình chính bị kết thúc.
 */
public class RestartActivity extends Activity {
    private static final String EXTRA_PID = "pid";

    static void start(Context context) {
        context.startActivity(new Intent(context, RestartActivity.class)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .putExtra(EXTRA_PID, Process.myPid()));
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // Chắc chắn tiến trình cũ đã hết, nếu không MainActivity lại được mở trong đó.
        Process.killProcess(getIntent().getIntExtra(EXTRA_PID, -1));
        startActivity(Intent.makeRestartActivityTask(new Intent(this, MainActivity.class).getComponent()));
        finish();
        Runtime.getRuntime().exit(0);
    }
}
