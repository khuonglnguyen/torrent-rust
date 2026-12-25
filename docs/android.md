# Chuẩn bị cho bản Android

Chưa có app Android. `crates/core` và `crates/ui` đã compile được cho `aarch64-linux-android`; tài liệu này ghi những gì crate Android cần làm.

## Kiểm tra compile

```bash
rustup target add aarch64-linux-android
export NDK_BIN=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
export CC_aarch64_linux_android=$NDK_BIN/aarch64-linux-android26-clang
export CXX_aarch64_linux_android=$NDK_BIN/aarch64-linux-android26-clang++
export AR_aarch64_linux_android=$NDK_BIN/llvm-ar

cargo check --target aarch64-linux-android -p movie-torrent-core
cargo check --target aarch64-linux-android -p movie-torrent-ui --features eframe/android-game-activity
```

## Chọn giao diện

- **Dùng lại egui**: tạo `crates/android` (`cdylib`), phụ thuộc `core` và `ui`, tự cài đặt `Platform` rồi gọi `MovieApp::new`. Bố cục hiện tại dành cho màn hình rộng (sidebar 220 px, bảng nhiều cột, hộp thoại 640 px) nên phải làm thêm bố cục cho điện thoại trong `crates/ui/src/app`.
- **Kotlin/Compose**: chỉ dùng `core`, nối qua JNI hoặc UniFFI.

## Việc bắt buộc của crate Android

1. **Khởi tạo TLS trước mọi request.** `reqwest` dùng `rustls-platform-verifier`, trên Android sẽ panic nếu chưa gọi `rustls_platform_verifier::android::init_with_env(...)`. Phải kèm thành phần Kotlin của thư viện này trong Gradle.
2. **Truyền `state_dir`** trong `DownloaderConfig` (ví dụ `Context.getFilesDir()`). Android không có thư mục mặc định, bỏ trống sẽ lỗi khi khởi tạo.
3. **Truyền `output_dir` là đường dẫn thật**, ví dụ `Context.getExternalFilesDir()`. `librqbit` ghi file trực tiếp nên không nhận URI `content://` của bộ chọn thư mục.
4. **`Platform`**: `has_window()` trả `false` để ẩn nút cửa sổ; `has_folders()` trả `false` nếu chưa hỗ trợ đổi thư mục.
5. **Quyền và chạy nền**: khai báo `INTERNET`; cần foreground service để tải tiếp khi app bị ẩn.
