package app.movietorrent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.os.Process;

/**
 * Reopens the app in a new process. Runs in its own process (see the manifest) so it survives
 * the main process being killed.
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
        // Make sure the old process is gone, otherwise MainActivity would be opened inside it
        // again.
        Process.killProcess(getIntent().getIntExtra(EXTRA_PID, -1));
        startActivity(Intent.makeRestartActivityTask(new Intent(this, MainActivity.class).getComponent()));
        finish();
        Runtime.getRuntime().exit(0);
    }
}
