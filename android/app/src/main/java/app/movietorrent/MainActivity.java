package app.movietorrent;

import android.Manifest;
import android.app.DownloadManager;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Process;
import android.text.InputType;
import android.util.DisplayMetrics;
import android.util.Log;
import android.util.TypedValue;
import android.view.KeyEvent;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.Toast;

import androidx.appcompat.app.AlertDialog;
import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;

import com.google.androidgamesdk.GameActivity;

import java.io.File;
import java.io.IOException;

/**
 * Vỏ Android của app. Giao diện và engine nằm ở Rust (crates/android); các hàm public dưới đây
 * được Rust gọi từ luồng khác qua JNI (crates/android/src/java.rs).
 */
public class MainActivity extends GameActivity {
    private static final String TAG = "MovieTorrent";

    static {
        System.loadLibrary("movie_torrent_android");
    }

    private boolean askedNotificationPermission;

    private native void onBack();

    private native void onTextSizeChanged();

    private native void onText(String text);

    private native void shutdownEngine();

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // Chừa thanh trạng thái, thanh điều hướng và tai thỏ.
        ViewCompat.setOnApplyWindowInsetsListener(findViewById(android.R.id.content), (view, insets) -> {
            Insets bars = insets.getInsets(
                    WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout());
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return insets;
        });
        applySystemBarColors(getResources().getConfiguration());
    }

    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        applySystemBarColors(config);
        // Đổi cỡ chữ lúc app ở nền thì hệ thống gọi hàm này khi app hiện lại.
        onTextSizeChanged();
    }

    /** Cùng màu với thanh tiêu đề của giao diện (Palette.sidebar trong crates/ui). */
    private void applySystemBarColors(Configuration config) {
        boolean dark = (config.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        int color = Color.parseColor(dark ? "#2A2A2D" : "#ECEBEF");
        getWindow().setStatusBarColor(color);
        getWindow().setNavigationBarColor(color);
        getWindow().getDecorView().setBackgroundColor(color);
        WindowInsetsControllerCompat bars = WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
        bars.setAppearanceLightStatusBars(!dark);
        bars.setAppearanceLightNavigationBars(!dark);
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() != KeyEvent.KEYCODE_BACK) {
            return super.dispatchKeyEvent(event);
        }
        if (event.getAction() == KeyEvent.ACTION_UP && !event.isCanceled()) {
            onBack();
        }
        return true;
    }

    /**
     * Vòng lặp giao diện Rust không tạo lại được trong cùng tiến trình, nên activity bị huỷ (vuốt
     * khỏi danh sách gần đây) thì lưu trạng thái rồi kết thúc luôn tiến trình. Nếu hệ thống chỉ
     * muốn tạo lại activity, ví dụ khi đổi màu theo hình nền, thì mở lại app ở tiến trình mới.
     */
    @Override
    protected void onDestroy() {
        DownloadService.update(this, false, "", 0);
        shutdownEngine();
        if (isChangingConfigurations()) {
            RestartActivity.start(this);
        }
        Process.killProcess(Process.myPid());
        super.onDestroy();
    }

    // ---------------------------------------------------------------- Rust gọi vào

    /**
     * Android 11 trở lên cho app ghi thẳng vào Download mà không cần quyền; bản cũ hơn dùng thư
     * mục riêng của app trên bộ nhớ chung.
     */
    public String downloadDir() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            File shared = new File(
                    Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "MovieTorrent");
            if (isWritable(shared)) {
                return shared.getPath();
            }
        }
        File own = getExternalFilesDir(Environment.DIRECTORY_MOVIES);
        return (own != null ? own : new File(getFilesDir(), "movies")).getPath();
    }

    private static boolean isWritable(File dir) {
        try {
            if (!dir.isDirectory() && !dir.mkdirs()) {
                return false;
            }
            return File.createTempFile("probe", ".tmp", dir).delete();
        } catch (IOException e) {
            Log.w(TAG, "Không ghi được vào " + dir, e);
            return false;
        }
    }

    /** Dùng TypedValue thay vì nhân fontScale, vì từ Android 14 chữ không phóng theo tỉ lệ thẳng. */
    public float spToDp(float sp) {
        DisplayMetrics metrics = getResources().getDisplayMetrics();
        return TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, sp, metrics) / metrics.density;
    }

    public void copyText(String text) {
        runOnUiThread(() -> {
            getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("magnet", text));
            // Từ Android 13 hệ thống tự hiện thông báo đã copy.
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                Toast.makeText(this, R.string.copied, Toast.LENGTH_SHORT).show();
            }
        });
    }

    public void askText(String current) {
        runOnUiThread(() -> {
            EditText input = new EditText(this);
            input.setSingleLine();
            input.setInputType(InputType.TYPE_CLASS_TEXT);
            input.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
            input.setHint(R.string.search_hint);
            input.setText(current);
            input.selectAll();

            FrameLayout frame = new FrameLayout(this);
            int margin = Math.round(20 * getResources().getDisplayMetrics().density);
            frame.setPadding(margin, margin / 2, margin, 0);
            frame.addView(input);

            AlertDialog dialog = new AlertDialog.Builder(this)
                    .setTitle(R.string.search_title)
                    .setView(frame)
                    .setPositiveButton(R.string.search, (d, which) -> onText(input.getText().toString()))
                    .setNegativeButton(android.R.string.cancel, null)
                    .create();
            input.setOnEditorActionListener((view, action, event) -> {
                onText(input.getText().toString());
                dialog.dismiss();
                return true;
            });
            dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
            dialog.show();
            input.requestFocus();
        });
    }

    public void openDownloads() {
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(DownloadManager.ACTION_VIEW_DOWNLOADS));
            } catch (ActivityNotFoundException e) {
                Toast.makeText(this, downloadDir(), Toast.LENGTH_LONG).show();
            }
        });
    }

    public void leave() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    public void setDownloading(boolean active, String text, int percent) {
        runOnUiThread(() -> {
            if (active && !askedNotificationPermission) {
                askedNotificationPermission = true;
                askNotificationPermission();
            }
            DownloadService.update(this, active, text, percent);
        });
    }

    private void askNotificationPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 0);
        }
    }

    public void showFatal(String message) {
        runOnUiThread(() -> new AlertDialog.Builder(this)
                .setTitle(R.string.fatal_title)
                .setMessage(message)
                .setPositiveButton(android.R.string.ok, null)
                .setOnDismissListener(d -> finishAndRemoveTask())
                .show());
    }
}
