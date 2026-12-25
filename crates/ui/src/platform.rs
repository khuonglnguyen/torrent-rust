//! Những việc giao diện cần hệ điều hành làm hộ. Mỗi nền tảng tự cài đặt [`Platform`].

use std::path::{Path, PathBuf};

use eframe::egui::{self, FontData};

/// Font giao diện. Thiếu thì dùng font có sẵn của egui.
#[derive(Default)]
pub struct UiFonts {
    pub regular: Option<FontData>,
    pub bold: Option<FontData>,
}

pub trait Platform {
    fn fonts(&self) -> UiFonts {
        UiFonts::default()
    }

    /// App chạy trong cửa sổ không viền và phải tự vẽ nút đóng/thu nhỏ/phóng to.
    /// `false`: toàn màn hình, điều khiển bằng chạm.
    fn has_window(&self) -> bool;

    /// `false` thì ẩn các nút mở thư mục và `open_dir` không bao giờ được gọi.
    fn can_open_dir(&self) -> bool;

    /// Mở thư mục bằng trình quản lý file.
    fn open_dir(&self, dir: &Path);

    /// `false` thì ẩn nút đổi thư mục và `pick_dir` không bao giờ được gọi.
    fn can_pick_dir(&self) -> bool {
        false
    }

    /// Cho người dùng chọn thư mục rồi gọi `on_picked`; không gọi nếu huỷ. Có thể trả về
    /// ngay và gọi `on_picked` sau, từ luồng khác.
    fn pick_dir(&self, _current: &Path, _on_picked: Box<dyn FnOnce(PathBuf) + Send>) {}

    fn copy_text(&self, ctx: &egui::Context, text: String) {
        ctx.copy_text(text);
    }

    /// `true`: nhập chữ qua hộp thoại của hệ điều hành ([`Platform::ask_text`]) thay vì
    /// gõ thẳng vào ô của egui.
    fn uses_text_dialog(&self) -> bool {
        false
    }

    /// Hỏi người dùng một dòng chữ; cách gọi lại giống `pick_dir`.
    fn ask_text(&self, _current: &str, _on_done: Box<dyn FnOnce(String) + Send>) {}

    /// Người dùng vừa bấm nút Back của hệ thống? Đọc xong thì xoá.
    fn take_back_press(&self) -> bool {
        false
    }

    /// Back ở màn hình gốc: đưa app xuống nền.
    fn leave(&self) {}

    /// Đổi cỡ chữ gốc sang cỡ theo cài đặt cỡ chữ của hệ thống. Không nhất thiết tuyến tính:
    /// từ Android 14, chữ to được phóng ít hơn chữ nhỏ.
    fn text_size(&self, size: f32) -> f32 {
        size
    }

    /// Cài đặt cỡ chữ của hệ thống vừa đổi? Đọc xong thì xoá.
    fn take_text_size_change(&self) -> bool {
        false
    }

    /// Chế độ tối của hệ thống, nếu egui không tự nhận ra.
    fn dark_mode(&self) -> Option<bool> {
        None
    }
}
