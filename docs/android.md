# Bản Android

Giao diện egui và engine tải dùng chung với desktop (`crates/ui`, `crates/core`). Phần riêng của Android:

| Thư mục | Vai trò |
|---|---|
| `crates/android` | Thư viện Rust: `android_main`, cài đặt `Platform`, cầu nối JNI |
| `android/` | Project Gradle: activity, foreground service, kiểm tra chứng chỉ, icon |

## Build

Cần JDK 17+, Android SDK (platform 36), NDK 28.2.13676358 và Rust:

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk

export ANDROID_HOME=~/Android/Sdk      # nơi cài Android SDK
cd android
./gradlew assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Gradle tự gọi `cargo ndk`, và luôn build Rust ở profile release. Mặc định chỉ build cho điện thoại 64-bit. Muốn thêm kiến trúc khác, ví dụ cho máy ảo: `rustup target add x86_64-linux-android` rồi `./gradlew assembleDebug -Pabis=arm64-v8a,x86_64`.

APK debug được ký bằng khoá debug của từng máy, nên APK build ở hai máy khác nhau không cài đè lên nhau được. Muốn phát hành thì cần cấu hình khoá ký riêng.

Phiên bản app lấy từ `Cargo.toml` ở thư mục gốc.

## Cách hoạt động

- **Nơi lưu phim**: `Download/MovieTorrent` từ Android 11; bản cũ hơn dùng thư mục riêng của app (`Android/data/app.movietorrent/files/Movies`).
- **Chạy nền**: khi có torrent đang tải, `DownloadService` giữ app sống và hiện tiến độ. Tải xong thì service tự dừng. Vuốt app khỏi danh sách gần đây là thoát hẳn; mở lại sẽ tải tiếp.
- **Nhập chữ**: qua hộp thoại của Android, vì winit bỏ qua chữ từ bàn phím mềm của `GameActivity`.
- **Cuộn**: `crates/ui/src/scroll.rs` trôi theo đường cong của `OverScroller`, xa hơn khoảng 60% (chỉnh ở `FRICTION_SCALE`), thay cho đà có sẵn của egui. Vùng cuộn dọc mới nên dùng `scroll::show`.
- **Cỡ chữ**: theo cài đặt cỡ chữ của Android, đổi là áp dụng ngay. Các cỡ nằm ở phần "cỡ chữ" trong `crates/ui/src/theme.rs`, mỗi vai trò có một cỡ cho desktop và một cỡ (sp) cho Android. Chữ mới thì chọn vai trò có sẵn, đừng ghi số; kích thước chứa chữ phải tính từ chiều cao dòng.
- **Bố cục**: cạnh ngắn của màn hình dưới 600 dp (nhân thêm hệ số cỡ chữ) dùng `crates/ui/src/app/compact.rs`; máy tính bảng dùng bố cục như desktop.

## Những chỗ dễ vướng

- **`targetSdk` là 34 có chủ đích**: từ 35, Android giới hạn service loại `dataSync` 6 giờ mỗi ngày.
- **Activity bị tạo lại**: winit chỉ tạo được một event loop trong mỗi tiến trình. Khi hệ thống buộc tạo lại activity, `RestartActivity` mở lại app ở tiến trình mới.
- **`CertificateVerifier.java`** là phần Java mà crate `rustls-platform-verifier` gọi tới. Tên lớp và chữ ký hàm phải khớp phiên bản crate đó; khi nâng phiên bản nhớ kiểm tra lại. Bản này không kiểm tra chứng chỉ bị thu hồi.
- **`games-activity`** phải đúng phiên bản mà crate `android-activity` hỗ trợ.
