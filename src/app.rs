//! Giao diện desktop (egui).

use std::cmp::Reverse;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};

use crate::downloader::{DownloadInfo, Downloader, State};
use crate::search::{Category, Searcher, TorrentResult, human_size};

enum Msg {
    Results(Result<Vec<TorrentResult>, String>),
    Status(String),
}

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
    rt: tokio::runtime::Runtime,
    searcher: Arc<Searcher>,
    downloader: Downloader,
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
}

impl MovieApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        rt: tokio::runtime::Runtime,
        downloader: Downloader,
    ) -> anyhow::Result<Self> {
        setup_fonts(&cc.egui_ctx);
        let (tx, rx) = channel();
        let output_dir = downloader.output_dir.clone();
        Ok(Self {
            rt,
            searcher: Arc::new(Searcher::new()?),
            downloader,
            tx,
            rx,
            tab: Tab::Search,
            query: String::new(),
            category: Category::HdMovies,
            results: Vec::new(),
            sort_by: SortBy::Seeders,
            min_seeders: 1,
            searching: false,
            status: "Nhập tên phim rồi bấm Enter để tìm.".into(),
            output_dir,
            downloads: Vec::new(),
            last_refresh: Instant::now() - Duration::from_secs(10),
            confirm_remove: None,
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
        self.rt.spawn(async move {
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
        let session = self.downloader.session();
        let (magnet, dir, tx, ctx) = (t.magnet(), self.output_dir.clone(), self.tx.clone(), ctx.clone());
        let title = t.name.clone();
        self.status = format!("Đang thêm: {title}");
        self.rt.spawn(async move {
            let msg = match Downloader::add_magnet(session, magnet, dir).await {
                Ok(name) => format!("Đã bắt đầu tải: {name}"),
                Err(e) => format!("Lỗi khi thêm \"{title}\": {e:#}"),
            };
            let _ = tx.send(Msg::Status(msg));
            ctx.request_repaint();
        });
    }

    fn run_action<F>(&self, ctx: &egui::Context, fut: F)
    where
        F: std::future::Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.rt.spawn(async move {
            if let Err(e) = fut.await {
                let _ = tx.send(Msg::Status(format!("Lỗi: {e:#}")));
            }
            ctx.request_repaint();
        });
    }

    fn poll_messages(&mut self) {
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

    // ---------- giao diện ----------

    fn ui_search(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Tên phim, ví dụ: Interstellar 2014")
                    .desired_width(380.0),
            );
            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.start_search(&ctx, false);
            }
            egui::ComboBox::from_id_salt("category")
                .selected_text(self.category.label())
                .show_ui(ui, |ui| {
                    for c in Category::ALL {
                        ui.selectable_value(&mut self.category, c, c.label());
                    }
                });
            let busy = self.searching;
            if ui.add_enabled(!busy, egui::Button::new("🔍 Tìm")).clicked() {
                self.start_search(&ctx, false);
            }
            if ui.add_enabled(!busy, egui::Button::new("🔥 Top 100")).clicked() {
                self.start_search(&ctx, true);
            }
            if busy {
                ui.spinner();
            }
        });

        ui.horizontal(|ui| {
            ui.label("Sắp xếp:");
            let before = self.sort_by;
            ui.selectable_value(&mut self.sort_by, SortBy::Seeders, "Seeders");
            ui.selectable_value(&mut self.sort_by, SortBy::Size, "Dung lượng");
            ui.selectable_value(&mut self.sort_by, SortBy::Added, "Mới nhất");
            ui.selectable_value(&mut self.sort_by, SortBy::Name, "Tên");
            if before != self.sort_by {
                self.apply_sort();
            }
            ui.separator();
            ui.label("Seeders tối thiểu:");
            ui.add(egui::DragValue::new(&mut self.min_seeders).range(0..=10_000));
        });
        ui.separator();

        let mut to_download: Option<TorrentResult> = None;
        let min_seeders = self.min_seeders;
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("results")
                .striped(true)
                .num_columns(5)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    ui.strong("Tên");
                    ui.strong("Dung lượng");
                    ui.strong("Seed");
                    ui.strong("Leech");
                    ui.strong("");
                    ui.end_row();

                    for t in self.results.iter().filter(|t| t.seeders >= min_seeders) {
                        ui.hyperlink_to(&t.name, t.page_url())
                            .on_hover_text(format!("Người đăng: {}", t.username));
                        ui.label(human_size(t.size));
                        ui.label(RichText::new(t.seeders.to_string()).color(seed_color(t.seeders)));
                        ui.label(t.leechers.to_string());
                        ui.horizontal(|ui| {
                            if ui.button("⬇ Tải").clicked() {
                                to_download = Some(t.clone());
                            }
                            if ui.button("🧲").on_hover_text("Copy magnet link").clicked() {
                                ui.ctx().copy_text(t.magnet());
                            }
                        });
                        ui.end_row();
                    }
                });
        });
        if let Some(t) = to_download {
            self.start_download(&ctx, &t);
        }
    }

    fn ui_downloads(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(format!("Thư mục lưu: {}", self.output_dir.display()));
            if ui.button("📁 Đổi…").clicked()
                && let Some(dir) = rfd::FileDialog::new()
                    .set_directory(&self.output_dir)
                    .pick_folder()
            {
                self.output_dir = dir;
                self.status = "Torrent thêm mới sẽ được lưu vào thư mục vừa chọn.".into();
            }
            if ui.button("📂 Mở thư mục").clicked() {
                let _ = std::process::Command::new("xdg-open")
                    .arg(&self.output_dir)
                    .spawn();
            }
        });
        ui.separator();

        if self.downloads.is_empty() {
            ui.label("Chưa có torrent nào. Vào tab Tìm kiếm và bấm ⬇ Tải.");
            return;
        }

        let session = self.downloader.session();
        let mut remove_req = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for d in &self.downloads {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.strong(&d.name);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("🗑").on_hover_text("Xoá khỏi danh sách").clicked() {
                                remove_req = Some((d.id, d.name.clone()));
                            }
                            match d.state {
                                State::Paused | State::Error => {
                                    if ui.button("▶ Tiếp tục").clicked() {
                                        self.run_action(&ctx, Downloader::resume(session.clone(), d.id));
                                    }
                                }
                                _ => {
                                    if ui.button("⏸ Tạm dừng").clicked() {
                                        self.run_action(&ctx, Downloader::pause(session.clone(), d.id));
                                    }
                                }
                            }
                        });
                    });
                    ui.add(
                        egui::ProgressBar::new(d.fraction())
                            .show_percentage()
                            .animate(d.state == State::Downloading),
                    );
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(d.state.label()).color(state_color(d.state)));
                        ui.separator();
                        ui.label(format!(
                            "{} / {}",
                            human_size(d.progress_bytes),
                            human_size(d.total_bytes)
                        ));
                        ui.separator();
                        ui.label(format!("↓ {:.2} MiB/s  ↑ {:.2} MiB/s", d.down_mbps, d.up_mbps));
                        ui.separator();
                        ui.label(format!("Peers: {}", d.peers));
                        if let Some(eta) = &d.eta {
                            ui.separator();
                            ui.label(format!("Còn lại: {eta}"));
                        }
                    });
                    if let Some(e) = &d.error {
                        ui.colored_label(Color32::LIGHT_RED, e);
                    }
                });
                ui.add_space(4.0);
            }
        });
        if remove_req.is_some() {
            self.confirm_remove = remove_req;
        }
    }

    fn ui_confirm_remove(&mut self, ctx: &egui::Context) {
        let Some((id, name)) = self.confirm_remove.clone() else {
            return;
        };
        let mut close = false;
        egui::Modal::new(egui::Id::unique("confirm_remove")).show(ctx, |ui| {
            ui.heading("Xoá torrent?");
            ui.label(&name);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let session = self.downloader.session();
                if ui.button("Chỉ xoá khỏi danh sách").clicked() {
                    self.run_action(ctx, Downloader::remove(session.clone(), id, false));
                    close = true;
                }
                if ui
                    .button(RichText::new("Xoá cả file đã tải").color(Color32::LIGHT_RED))
                    .clicked()
                {
                    self.run_action(ctx, Downloader::remove(session, id, true));
                    close = true;
                }
                if ui.button("Huỷ").clicked() {
                    close = true;
                }
            });
        });
        if close {
            self.confirm_remove = None;
        }
    }
}

impl eframe::App for MovieApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_messages();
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

        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("🎬 Movie Torrent");
                ui.separator();
                ui.selectable_value(&mut self.tab, Tab::Search, "🔍 Tìm kiếm");
                let active = self
                    .downloads
                    .iter()
                    .filter(|d| d.state == State::Downloading)
                    .count();
                ui.selectable_value(
                    &mut self.tab,
                    Tab::Downloads,
                    format!("⬇ Đang tải ({active}/{})", self.downloads.len()),
                );
            });
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let down: f64 = self.downloads.iter().map(|d| d.down_mbps).sum();
                    let up: f64 = self.downloads.iter().map(|d| d.up_mbps).sum();
                    ui.label(format!("Tổng ↓ {down:.2} MiB/s  ↑ {up:.2} MiB/s"));
                });
            });
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Search => self.ui_search(ui),
            Tab::Downloads => self.ui_downloads(ui),
        });

        self.ui_confirm_remove(&ctx);
    }
}

fn seed_color(n: u64) -> Color32 {
    match n {
        0..=4 => Color32::LIGHT_RED,
        5..=49 => Color32::YELLOW,
        _ => Color32::LIGHT_GREEN,
    }
}

fn state_color(s: State) -> Color32 {
    match s {
        State::Downloading => Color32::LIGHT_BLUE,
        State::Seeding => Color32::LIGHT_GREEN,
        State::Paused => Color32::GRAY,
        State::Error => Color32::LIGHT_RED,
        State::Initializing => Color32::YELLOW,
    }
}

/// Thêm font hệ thống làm fallback để hiển thị đủ dấu tiếng Việt.
fn setup_fonts(ctx: &egui::Context) {
    const CANDIDATES: &[&str] = &[
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    let Some(bytes) = CANDIDATES.iter().find_map(|p| std::fs::read(p).ok()) else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "system".into(),
        Arc::new(egui::FontData::from_owned(bytes)),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "system".into());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("system".into());
    ctx.set_fonts(fonts);
}
