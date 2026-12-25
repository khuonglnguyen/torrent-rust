//! Những việc giao diện cần hệ điều hành làm hộ. Mỗi nền tảng tự cài đặt [`Platform`].

use std::path::{Path, PathBuf};

/// Nội dung file font (TTF/OTF). Thiếu thì dùng font có sẵn của egui.
#[derive(Default)]
pub struct UiFonts {
    pub regular: Option<Vec<u8>>,
    pub bold: Option<Vec<u8>>,
}

pub trait Platform {
    fn fonts(&self) -> UiFonts {
        UiFonts::default()
    }

    /// App chạy trong cửa sổ không viền và phải tự vẽ nút đóng/thu nhỏ/phóng to.
    fn has_window(&self) -> bool;

    /// Người dùng mở và đổi được thư mục lưu. `false` thì ẩn các nút liên quan, và
    /// `open_dir`, `pick_dir` không bao giờ được gọi.
    fn has_folders(&self) -> bool;

    /// Mở thư mục bằng trình quản lý file.
    fn open_dir(&self, dir: &Path);

    /// Cho người dùng chọn thư mục rồi gọi `on_picked`; không gọi nếu huỷ. Có thể trả về
    /// ngay và gọi `on_picked` sau, từ luồng khác.
    fn pick_dir(&self, current: &Path, on_picked: Box<dyn FnOnce(PathBuf) + Send>);
}
