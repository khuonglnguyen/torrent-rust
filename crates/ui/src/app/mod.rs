//! Ứng dụng egui: trạng thái, tác vụ nền và khung cửa sổ. Từng màn hình nằm ở module con.

mod compact;
mod dialogs;
mod downloads;
mod search;
mod sidebar;
mod toolbar;
mod widgets;

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText, Stroke};
use movie_torrent_core::downloader::{DownloadInfo, Downloader, State};
use movie_torrent_core::search::{Category, MovieDetails, Searcher, TorrentResult, title_query};

use crate::platform::Platform;
use crate::theme::{self, Palette, SIDEBAR_WIDTH, TOOLBAR_HEIGHT, WindowChrome};

enum Msg {
    Results(Result<Vec<TorrentResult>, String>),
    Status(String),
    /// Người dùng vừa chọn thư mục lưu mới.
    OutputDir(PathBuf),
    /// Người dùng vừa nhập từ khoá qua hộp thoại của hệ điều hành.
    Query(String),
    Poster(String, Option<egui::ColorImage>),
    Details(String, Result<Option<(MovieDetails, Option<egui::ColorImage>)>, String>),
}

/// Thông tin chi tiết theo khoá poster.
enum Details {
    Loading,
    Ready(Box<MovieDetails>, Option<egui::TextureHandle>),
    Missing,
    Failed(String),
}

/// Hộp thoại chi tiết đang mở.
struct DetailView {
    key: Option<String>,
    name: String,
    torrent: Option<TorrentResult>,
}

/// Poster đã tải (hoặc đang tải / không có) theo khoá `poster_key`.
enum Poster {
    Loading,
    Ready(egui::TextureHandle),
    Missing,
}

/// Số request poster chạy song song.
const POSTER_CONCURRENCY: usize = 6;

/// Cạnh ngắn của màn hình (điểm) nhỏ hơn mức này thì dùng bố cục điện thoại.
/// Chữ càng to thì càng cần nhiều chỗ, nên mức này nhân với hệ số cỡ chữ.
const COMPACT_BELOW: f32 = 600.0;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Search,
    Downloads,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum SortBy {
    Seeders,
    Size,
    Name,
    Added,
}

pub struct MovieApp {
    /// `Option` để có thể lấy ra và tắt runtime khi thoát app (xem `on_exit`).
    rt: Option<tokio::runtime::Runtime>,
    handle: tokio::runtime::Handle,
    searcher: Arc<Searcher>,
    downloader: Downloader,
    platform: Box<dyn Platform>,
    /// Hệ số cỡ chữ của hệ thống (≥ 1), để nới các kích thước cố định theo chữ.
    text_scale: f32,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,

    tab: Tab,
    query: String,
    category: Category,
    results: Vec<TorrentResult>,
    sort_by: SortBy,
    min_seeders: u64,
    searching: bool,
    status: String,

    output_dir: PathBuf,
    downloads: Vec<DownloadInfo>,
    last_refresh: Instant,
    confirm_remove: Option<(usize, String)>,
    show_about: bool,

    posters: HashMap<String, Poster>,
    poster_slots: Arc<tokio::sync::Semaphore>,
    details: HashMap<String, Details>,
    detail_view: Option<DetailView>,
}

impl MovieApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        rt: tokio::runtime::Runtime,
        downloader: Downloader,
        output_dir: PathBuf,
        platform: Box<dyn Platform>,
    ) -> anyhow::Result<Self> {
        let touch = !platform.has_window();
        theme::setup(&cc.egui_ctx, platform.fonts(), touch);
        let text_scale = theme::apply_text_sizes(&cc.egui_ctx, touch, |size| platform.text_size(size));
        let (tx, rx) = channel();
        let status = if platform.uses_text_dialog() {
            "Chạm vào ô tìm kiếm để bắt đầu."
        } else {
            "Nhập tên phim rồi bấm Enter để tìm."
        };
        Ok(Self {
            handle: rt.handle().clone(),
            rt: Some(rt),
            searcher: Arc::new(Searcher::new()?),
            downloader,
            platform,
            text_scale,
            tx,
            rx,
            tab: Tab::Search,
            query: String::new(),
            category: Category::HdMovies,
            results: Vec::new(),
            sort_by: SortBy::Seeders,
            min_seeders: 1,
            searching: false,
            status: status.into(),
            output_dir,
            downloads: Vec::new(),
            last_refresh: Instant::now() - Duration::from_secs(10),
            confirm_remove: None,
            show_about: false,
            posters: HashMap::new(),
            poster_slots: Arc::new(tokio::sync::Semaphore::new(POSTER_CONCURRENCY)),
            details: HashMap::new(),
            detail_view: None,
        })
    }

    // ---------- tác vụ nền ----------

    fn start_search(&mut self, ctx: &egui::Context, top100: bool) {
        if !top100 && self.query.trim().is_empty() {
            self.status = "Hãy nhập từ khoá.".into();
            return;
        }
        self.searching = true;
        self.status = if top100 {
            format!("Đang tải Top 100 – {}…", self.category.label())
        } else {
            format!("Đang tìm \"{}\"…", self.query.trim())
        };
        let searcher = self.searcher.clone();
        let (q, cat, tx, ctx) = (self.query.clone(), self.category, self.tx.clone(), ctx.clone());
        self.handle.spawn(async move {
            let res = if top100 {
                searcher.top100(cat).await
            } else {
                searcher.search(&q, cat).await
            };
            let _ = tx.send(Msg::Results(res.map_err(|e| format!("{e:#}"))));
            ctx.request_repaint();
        });
    }

    fn start_download(&mut self, ctx: &egui::Context, t: &TorrentResult) {
        let downloader = self.downloader.clone();
        let (magnet, dir, tx, ctx) = (t.magnet(), self.output_dir.clone(), self.tx.clone(), ctx.clone());
        let title = t.name.clone();
        self.status = format!("Đang thêm: {title}");
        self.handle.spawn(async move {
            let msg = match downloader.add_magnet(magnet, dir).await {
                Ok(name) => format!("Đã bắt đầu tải: {name}"),
                Err(e) => format!("Lỗi khi thêm \"{title}\": {e:#}"),
            };
            let _ = tx.send(Msg::Status(msg));
            ctx.request_repaint();
        });
    }

    /// Bắt đầu tải poster cho các khoá chưa có trong cache.
    fn request_posters(&mut self, ctx: &egui::Context, keys: Vec<String>) {
        for key in keys {
            if self.posters.contains_key(&key) {
                continue;
            }
            self.posters.insert(key.clone(), Poster::Loading);
            let (searcher, slots, tx, ctx) =
                (self.searcher.clone(), self.poster_slots.clone(), self.tx.clone(), ctx.clone());
            self.handle.spawn(async move {
                let _permit = slots.acquire_owned().await;
                let img = match searcher.poster(&key).await {
                    Ok(Some(bytes)) => tokio::task::spawn_blocking(move || decode_image(&bytes))
                        .await
                        .ok()
                        .flatten(),
                    _ => None,
                };
                let _ = tx.send(Msg::Poster(key, img));
                ctx.request_repaint();
            });
        }
    }

    /// Mở hộp thoại chi tiết, tải thông tin nếu chưa có (hoặc lần trước bị lỗi).
    fn open_details(&mut self, ctx: &egui::Context, name: String, torrent: Option<TorrentResult>) {
        let key = match &torrent {
            Some(t) => t.poster_key(),
            None => title_query(&name),
        };
        self.detail_view = Some(DetailView { key: key.clone(), name, torrent });
        let Some(key) = key else { return };
        if matches!(self.details.get(&key), Some(Details::Loading | Details::Ready(..) | Details::Missing)) {
            return;
        }
        self.details.insert(key.clone(), Details::Loading);
        let (searcher, tx, ctx) = (self.searcher.clone(), self.tx.clone(), ctx.clone());
        self.handle.spawn(async move {
            let res = match searcher.details(&key).await {
                Ok(Some(mut d)) => {
                    let bytes = d.poster.take();
                    let img = match bytes {
                        Some(b) => tokio::task::spawn_blocking(move || decode_image(&b))
                            .await
                            .ok()
                            .flatten(),
                        None => None,
                    };
                    Ok(Some((d, img)))
                }
                Ok(None) => Ok(None),
                Err(e) => Err(format!("{e:#}")),
            };
            let _ = tx.send(Msg::Details(key, res));
            ctx.request_repaint();
        });
    }

    /// Chạy một thao tác trên engine ở nền; lỗi hiện ở thanh trạng thái.
    fn run_action<F, Fut>(&self, ctx: &egui::Context, action: F)
    where
        F: FnOnce(Downloader) -> Fut,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        let fut = action(self.downloader.clone());
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.handle.spawn(async move {
            if let Err(e) = fut.await {
                let _ = tx.send(Msg::Status(format!("Lỗi: {e:#}")));
            }
            ctx.request_repaint();
        });
    }

    /// Mở bộ chọn thư mục của hệ điều hành; kết quả về qua `Msg::OutputDir`.
    fn pick_output_dir(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.platform.pick_dir(
            &self.output_dir,
            Box::new(move |dir| {
                let _ = tx.send(Msg::OutputDir(dir));
                ctx.request_repaint();
            }),
        );
    }

    /// Nút Back của hệ thống: đóng hộp thoại, rồi về tab Tìm kiếm, rồi rời app.
    fn go_back(&mut self) {
        if self.confirm_remove.take().is_some() || self.detail_view.take().is_some() {
            return;
        }
        if self.show_about {
            self.show_about = false;
        } else if self.tab != Tab::Search {
            self.tab = Tab::Search;
        } else {
            self.platform.leave();
        }
    }

    fn poll_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Results(Ok(list)) => {
                    self.searching = false;
                    self.status = format!("Tìm thấy {} kết quả.", list.len());
                    self.results = list;
                    self.apply_sort();
                }
                Msg::Results(Err(e)) => {
                    self.searching = false;
                    self.status = format!("Lỗi tìm kiếm: {e}");
                }
                Msg::Status(s) => self.status = s,
                Msg::OutputDir(dir) => {
                    self.output_dir = dir;
                    self.status = "Torrent thêm mới sẽ được lưu vào thư mục vừa chọn.".into();
                }
                Msg::Query(q) => {
                    self.query = q;
                    self.tab = Tab::Search;
                    self.start_search(ctx, false);
                }
                Msg::Poster(key, img) => {
                    let entry = match img {
                        Some(img) => Poster::Ready(ctx.load_texture(
                            format!("poster:{key}"),
                            img,
                            egui::TextureOptions::LINEAR,
                        )),
                        None => Poster::Missing,
                    };
                    self.posters.insert(key, entry);
                }
                Msg::Details(key, res) => {
                    let entry = match res {
                        Ok(Some((d, img))) => {
                            let tex = img.map(|img| {
                                ctx.load_texture(format!("poster-lg:{key}"), img, egui::TextureOptions::LINEAR)
                            });
                            Details::Ready(Box::new(d), tex)
                        }
                        Ok(None) => Details::Missing,
                        Err(e) => Details::Failed(e),
                    };
                    self.details.insert(key, entry);
                }
            }
        }
    }

    fn apply_sort(&mut self) {
        match self.sort_by {
            SortBy::Seeders => self.results.sort_by_key(|t| Reverse(t.seeders)),
            SortBy::Size => self.results.sort_by_key(|t| Reverse(t.size)),
            SortBy::Name => self.results.sort_by_cached_key(|t| t.name.to_lowercase()),
            SortBy::Added => self.results.sort_by_key(|t| Reverse(t.added)),
        }
    }
}

impl MovieApp {
    fn sidebar_width(&self) -> f32 {
        SIDEBAR_WIDTH * self.text_scale
    }

    fn toolbar_height(&self) -> f32 {
        TOOLBAR_HEIGHT * self.text_scale
    }

    /// Bố cục desktop và máy tính bảng: sidebar, thanh công cụ, bảng kết quả.
    fn ui_wide(&mut self, ui: &mut egui::Ui, chrome: WindowChrome) {
        theme::paint_window(ui, chrome, self.sidebar_width());
        let p = Palette::of(ui);

        egui::Panel::left("sidebar")
            .exact_size(self.sidebar_width())
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 10,
                right: 10,
                top: 16,
                bottom: 14,
            }))
            .show(ui, |ui| self.ui_sidebar(ui, chrome));

        egui::Panel::top("toolbar")
            .exact_size(self.toolbar_height())
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(20, 0)))
            .show(ui, |ui| self.ui_toolbar(ui, chrome));

        egui::Panel::bottom("status")
            .exact_size(26.0 * self.text_scale)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(20, 0)))
            .show(ui, |ui| {
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [r.left_top() + egui::vec2(-20.0, 0.0), r.right_top() + egui::vec2(20.0, 0.0)],
                    Stroke::new(1.0, p.separator),
                );
                ui.horizontal_centered(|ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&self.status).font(theme::CAPTION.font(ui)).color(p.text_secondary))
                            .truncate(),
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(20, 14)))
            .show(ui, |ui| match self.tab {
                Tab::Search => self.ui_search(ui),
                Tab::Downloads => self.ui_downloads(ui, false),
            });
    }
}

impl eframe::App for MovieApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self) {
        // Dừng session torrent (lưu fastresume, đóng kết nối) nhưng không chờ quá lâu.
        self.handle.block_on(self.downloader.shutdown(Duration::from_secs(3)));
        // Drop Runtime mặc định chờ mọi task blocking kết thúc -> treo cửa sổ.
        // Tắt ở chế độ nền để thoát ngay.
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_messages(ctx);
        if self.platform.take_back_press() {
            self.go_back();
        }
        if self.platform.take_text_size_change() {
            let touch = !self.platform.has_window();
            self.text_scale = theme::apply_text_sizes(ctx, touch, |size| self.platform.text_size(size));
        }
        if let Some(dark) = self.platform.dark_mode() {
            let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
            if ctx.theme() != theme {
                ctx.set_theme(theme);
            }
        }
        if self.last_refresh.elapsed() >= Duration::from_millis(500) {
            self.downloads = self.downloader.list();
            self.last_refresh = Instant::now();
        }
        // Cập nhật tiến độ đều đặn khi đang có torrent hoạt động.
        if self
            .downloads
            .iter()
            .any(|d| matches!(d.state, State::Downloading | State::Initializing))
            || self.searching
        {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else {
            ctx.request_repaint_after(Duration::from_secs(2));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let chrome = if !self.platform.has_window() {
            WindowChrome::None
        } else if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            WindowChrome::Maximized
        } else {
            WindowChrome::Floating
        };
        if chrome == WindowChrome::None && ctx.content_rect().size().min_elem() < COMPACT_BELOW * self.text_scale {
            ui.painter().rect_filled(ctx.viewport_rect(), 0, Palette::of(ui).content);
            self.ui_compact(ui);
        } else {
            self.ui_wide(ui, chrome);
        }

        self.ui_confirm_remove(&ctx);
        self.ui_about(&ctx);
        self.ui_details(&ctx);
        theme::resize_edges(&ctx, chrome);
    }
}

/// Giải mã JPEG/PNG thành ảnh cho egui.
fn decode_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}
