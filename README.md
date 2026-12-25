# Movie Torrent

Ứng dụng cho Ubuntu và Android, viết bằng Rust: tìm phim trên The Pirate Bay (qua API apibay.org) rồi tải torrent ngay trong app, không cần cài µTorrent hay client nào khác.

## Build và chạy trên Ubuntu

```bash
# Cần Rust (rustup). Không cần libssl-dev vì dùng rustls.
cargo build --release
./target/release/movie-torrent                 # lưu vào ~/Downloads/MovieTorrent
./target/release/movie-torrent /mnt/phim       # hoặc chọn thư mục khác
```

## Tính năng

- Tìm theo từ khoá, lọc theo danh mục (Phim, Phim HD, Phim 4K, TV show…), xem Top 100.
- Sắp xếp theo seeders, dung lượng, ngày đăng, tên; lọc theo số seeders tối thiểu.
- Bấm **⬇ Tải** để tải luôn, hoặc **🧲** để copy magnet link.
- Tab **Đang tải**: thanh tiến độ, tốc độ ↓/↑, số peer, thời gian còn lại; tạm dừng, tiếp tục, xoá (có thể xoá cả file).
- Danh sách torrent được lưu lại: tắt app mở lại vẫn tải tiếp.

## Cấu trúc

Project là một Cargo workspace; phần dùng chung tách khỏi phần riêng của từng nền tảng.

| Crate | Vai trò |
|---|---|
| `crates/core` | Tìm kiếm (apibay.org, IMDb) và engine tải `librqbit`. Không có giao diện, không gắn với hệ điều hành |
| `crates/ui` | Giao diện `egui`; gọi hệ điều hành qua trait `Platform` |
| `crates/desktop` | Bản Ubuntu: cửa sổ, font hệ thống, chọn và mở thư mục, đóng gói `.deb` |
| `crates/android`, `android/` | Bản Android: thư viện Rust và project Gradle |

Đóng gói: `cargo deb -p movie-torrent`. Chạy test: `cargo test --workspace`.

Build và cách hoạt động của bản Android: xem [docs/android.md](docs/android.md).

## Lưu ý

- Nếu nhà mạng chặn apibay.org, hãy dùng DNS khác (1.1.1.1) hoặc VPN.
- Chỉ tải nội dung bạn có quyền tải; luật bản quyền tuỳ từng quốc gia.
