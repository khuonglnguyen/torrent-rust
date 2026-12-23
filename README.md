# Movie Torrent

Ứng dụng desktop cho Ubuntu, viết bằng Rust: tìm phim trên The Pirate Bay (qua API apibay.org) rồi tải torrent ngay trong app, không cần cài µTorrent hay client nào khác.

## Build và chạy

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

| File | Vai trò |
|---|---|
| `src/search.rs` | Gọi apibay.org, parse kết quả, tạo magnet link |
| `src/downloader.rs` | Engine tải dùng `librqbit` |
| `src/app.rs` | Giao diện `egui` |
| `src/main.rs` | Khởi tạo tokio runtime, engine và cửa sổ |

## Lưu ý

- Nếu nhà mạng chặn apibay.org, hãy dùng DNS khác (1.1.1.1) hoặc VPN.
- Chỉ tải nội dung bạn có quyền tải; luật bản quyền tuỳ từng quốc gia.
