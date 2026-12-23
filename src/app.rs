//! Giao diện desktop (egui).

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Stroke};

use crate::downloader::{DownloadInfo, Downloader, State};
use crate::search::{Category, MovieDetails, Searcher, TorrentResult, human_size, title_query};
use crate::theme::{self, Palette, SIDEBAR_WIDTH, TOOLBAR_HEIGHT};

enum Msg {
    Results(Result<Vec<TorrentResult>, String>),
    Status(String),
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
    ) -> anyhow::Result<Self> {
        theme::setup(&cc.egui_ctx);
        let (tx, rx) = channel();
        let output_dir = downloader.output_dir.clone();
        Ok(Self {
            handle: rt.handle().clone(),
            rt: Some(rt),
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
        let session = self.downloader.session();
        let (magnet, dir, tx, ctx) = (t.magnet(), self.output_dir.clone(), self.tx.clone(), ctx.clone());
        let title = t.name.clone();
        self.status = format!("Đang thêm: {title}");
        self.handle.spawn(async move {
            let msg = match Downloader::add_magnet(session, magnet, dir).await {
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

    fn run_action<F>(&self, ctx: &egui::Context, fut: F)
    where
        F: std::future::Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.handle.spawn(async move {
            if let Err(e) = fut.await {
                let _ = tx.send(Msg::Status(format!("Lỗi: {e:#}")));
            }
            ctx.request_repaint();
        });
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

    // ---------- giao diện ----------

    fn ui_sidebar(&mut self, ui: &mut egui::Ui, maximized: bool) {
        let p = Palette::of(ui);
        // Vùng kéo cửa sổ phía trên sidebar
        let top = egui::Rect::from_min_size(ui.max_rect().min - egui::vec2(10.0, 16.0), egui::vec2(SIDEBAR_WIDTH, TOOLBAR_HEIGHT));
        theme::drag_region(ui, top, maximized);

        ui.horizontal(|ui| {
            ui.add_space(4.0);
            theme::traffic_lights(ui, maximized);
        });
        ui.add_space(22.0);

        theme::section_header(ui, "Movie Torrent");
        if theme::sidebar_item(ui, self.tab == Tab::Search, "🔍", "Tìm kiếm", None).clicked() {
            self.tab = Tab::Search;
        }
        let active = self
            .downloads
            .iter()
            .filter(|d| d.state == State::Downloading)
            .count();
        if theme::sidebar_item(ui, self.tab == Tab::Downloads, "⬇", "Đang tải", Some(active))
            .clicked()
        {
            self.tab = Tab::Downloads;
        }

        ui.add_space(14.0);
        theme::section_header(ui, "Danh mục");
        for c in Category::ALL {
            let selected = self.tab == Tab::Search && self.category == c;
            if theme::sidebar_item(ui, selected, "🎞", c.label(), None).clicked() {
                self.category = c;
                self.tab = Tab::Search;
                let ctx = ui.ctx().clone();
                let top100 = self.query.trim().is_empty();
                self.start_search(&ctx, top100);
            }
        }

        // Tổng tốc độ ở chân sidebar
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            let down: f64 = self.downloads.iter().map(|d| d.down_mbps).sum();
            let up: f64 = self.downloads.iter().map(|d| d.up_mbps).sum();
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("↓ {down:.2}   ↑ {up:.2} MiB/s"))
                        .size(11.5)
                        .color(p.text_secondary),
                );
            });
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("{} torrent", self.downloads.len()))
                        .font(theme::title_font(11.5))
                        .color(p.text_secondary),
                );
            });
            ui.add_space(8.0);
            if theme::sidebar_item(ui, self.show_about, "ℹ", "Giới thiệu", None).clicked() {
                self.show_about = true;
            }
        });
    }

    fn ui_toolbar(&mut self, ui: &mut egui::Ui, maximized: bool) {
        let p = Palette::of(ui);
        let ctx = ui.ctx().clone();
        theme::drag_region(ui, ui.max_rect(), maximized);

        ui.horizontal_centered(|ui| {
            let title = match self.tab {
                Tab::Search => "Tìm kiếm",
                Tab::Downloads => "Đang tải",
            };
            ui.label(RichText::new(title).font(theme::title_font(16.0)).color(p.text));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match self.tab {
                Tab::Search => {
                    let busy = self.searching;
                    if ui
                        .add_enabled(!busy, egui::Button::new("🔥 Top 100"))
                        .on_hover_text(format!("Top 100 – {}", self.category.label()))
                        .clicked()
                    {
                        self.start_search(&ctx, true);
                    }
                    egui::ComboBox::from_id_salt("category")
                        .selected_text(self.category.label())
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for c in Category::ALL {
                                ui.selectable_value(&mut self.category, c, c.label());
                            }
                        });
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text("🔍  Tìm phim, ví dụ: Interstellar 2014")
                            .desired_width(300.0)
                            .margin(egui::Margin::symmetric(10, 5))
                            .background_color(p.field),
                    );
                    if edit.has_focus() {
                        ui.painter().rect_stroke(
                            edit.rect.expand(1.5),
                            8,
                            Stroke::new(3.0, p.accent.gamma_multiply(0.45)),
                            egui::StrokeKind::Outside,
                        );
                    }
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.start_search(&ctx, false);
                    }
                    if busy {
                        ui.spinner();
                    }
                }
                Tab::Downloads => {
                    if ui.button("📂 Mở thư mục").clicked() {
                        let _ = std::process::Command::new("xdg-open")
                            .arg(&self.output_dir)
                            .spawn();
                    }
                    if ui.button("📁 Đổi thư mục…").clicked()
                        && let Some(dir) = rfd::FileDialog::new()
                            .set_directory(&self.output_dir)
                            .pick_folder()
                    {
                        self.output_dir = dir;
                        self.status = "Torrent thêm mới sẽ được lưu vào thư mục vừa chọn.".into();
                    }
                }
            });
        });

        let r = ui.max_rect();
        ui.painter().line_segment(
            [r.left_bottom() + egui::vec2(-20.0, 0.0), r.right_bottom() + egui::vec2(20.0, 0.0)],
            Stroke::new(1.0, p.separator),
        );
    }

    fn ui_search(&mut self, ui: &mut egui::Ui) {
        let p = Palette::of(ui);
        let ctx = ui.ctx().clone();

        ui.horizontal(|ui| {
            if theme::segmented(
                ui,
                &mut self.sort_by,
                &[
                    (SortBy::Seeders, "Seeders"),
                    (SortBy::Size, "Dung lượng"),
                    (SortBy::Added, "Mới nhất"),
                    (SortBy::Name, "Tên"),
                ],
            ) {
                self.apply_sort();
            }
            ui.add_space(12.0);
            ui.label(RichText::new("Seeders tối thiểu").color(p.text_secondary));
            ui.add(egui::DragValue::new(&mut self.min_seeders).range(0..=10_000));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let shown = self
                    .results
                    .iter()
                    .filter(|t| t.seeders >= self.min_seeders)
                    .count();
                if !self.results.is_empty() {
                    ui.label(
                        RichText::new(format!("{shown} / {} kết quả", self.results.len()))
                            .color(p.text_secondary),
                    );
                }
            });
        });
        ui.add_space(10.0);

        if self.results.is_empty() {
            empty_state(
                ui,
                if self.searching { "⏳" } else { "🎬" },
                if self.searching { "Đang tìm…" } else { "Tìm phim để bắt đầu" },
                if self.searching {
                    "Đang lấy dữ liệu từ máy chủ, vui lòng chờ trong giây lát."
                } else {
                    "Nhập tên phim ở ô tìm kiếm phía trên rồi nhấn Enter, hoặc chọn một danh mục ở thanh bên."
                },
            );
            return;
        }

        // Bảng kết quả
        const COL_SIZE: f32 = 90.0;
        const COL_SEED: f32 = 64.0;
        const COL_LEECH: f32 = 64.0;
        const COL_ACT: f32 = 92.0;
        const ROW_H: f32 = 56.0;
        const THUMB: egui::Vec2 = egui::vec2(32.0, 48.0);
        let fixed = COL_SIZE + COL_SEED + COL_LEECH + COL_ACT;

        let header = |ui: &mut egui::Ui, text: &str, w: f32, align: egui::Align| {
            let layout = if align == egui::Align::Max {
                egui::Layout::right_to_left(egui::Align::Center)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            ui.allocate_ui_with_layout(
                egui::vec2(w, 20.0),
                layout,
                |ui| {
                    ui.set_width(w);
                    ui.label(RichText::new(text).font(theme::title_font(11.5)).color(p.text_secondary));
                },
            );
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(12.0);
            let name_w = (ui.available_width() - fixed - 12.0).max(120.0);
            ui.add_space(THUMB.x + 10.0);
            header(ui, "Tên", name_w - THUMB.x - 10.0, egui::Align::Min);
            header(ui, "Dung lượng", COL_SIZE, egui::Align::Max);
            header(ui, "Seed", COL_SEED, egui::Align::Max);
            header(ui, "Leech", COL_LEECH, egui::Align::Max);
        });
        let sep_y = ui.cursor().top();
        ui.painter().line_segment(
            [egui::pos2(ui.max_rect().left(), sep_y), egui::pos2(ui.max_rect().right(), sep_y)],
            Stroke::new(1.0, p.separator),
        );
        ui.add_space(2.0);

        let mut to_download: Option<TorrentResult> = None;
        let mut to_open: Option<TorrentResult> = None;
        let mut wanted_posters = Vec::new();
        let min_seeders = self.min_seeders;
        let posters = &self.posters;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, t) in self.results.iter().filter(|t| t.seeders >= min_seeders).enumerate() {
                let width = ui.available_width();
                // Cả dòng bấm được; các nút bên trong vẽ sau nên vẫn nhận click riêng.
                let (row, row_resp) = ui.allocate_exact_size(egui::vec2(width, ROW_H), egui::Sense::click());
                if !ui.is_rect_visible(row) {
                    continue;
                }
                if row_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    to_open = Some(t.clone());
                }
                let key = t.poster_key();
                let hovered = ui.rect_contains_pointer(row);
                if hovered {
                    ui.painter().rect_filled(row, 6, p.row_hover);
                } else if i % 2 == 1 {
                    ui.painter().rect_filled(row, 6, p.row_alt);
                }

                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row.shrink2(egui::vec2(12.0, 0.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let ui = &mut row_ui;
                ui.spacing_mut().item_spacing.x = 0.0;
                let name_w = (ui.available_width() - fixed).max(120.0);
                let (thumb, thumb_resp) = ui.allocate_exact_size(THUMB, egui::Sense::click());
                let state = key.as_ref().and_then(|k| posters.get(k));
                draw_poster(ui, thumb, state, &p);
                if thumb_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    to_open = Some(t.clone());
                }
                if let Some(k) = key.filter(|_| state.is_none()) {
                    wanted_posters.push(k);
                }
                ui.add_space(10.0);
                let name_w = name_w - THUMB.x - 10.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(name_w, ROW_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_width(name_w);
                        let link = ui
                            .add(
                                egui::Label::new(RichText::new(&t.name).color(p.text))
                                    .truncate()
                                    .sense(egui::Sense::click()),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(format!("{}\nNgười đăng: {}\nBấm để xem chi tiết", t.name, t.username));
                        if link.clicked() {
                            to_open = Some(t.clone());
                        }
                    },
                );
                let cell = |ui: &mut egui::Ui, w: f32, text: RichText| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(w, ROW_H),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.set_width(w);
                            ui.label(text);
                        },
                    );
                };
                cell(ui, COL_SIZE, RichText::new(human_size(t.size)).color(p.text_secondary));
                cell(
                    ui,
                    COL_SEED,
                    RichText::new(t.seeders.to_string())
                        .font(theme::title_font(13.0))
                        .color(seed_color(&p, t.seeders)),
                );
                cell(ui, COL_LEECH, RichText::new(t.leechers.to_string()).color(p.text_secondary));
                ui.allocate_ui_with_layout(
                    egui::vec2(COL_ACT, ROW_H),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if theme::pill_button(ui, "Tải", p.accent).clicked() {
                            to_download = Some(t.clone());
                        }
                        if theme::icon_button(ui, "🧲", "Copy magnet link").clicked() {
                            ui.ctx().copy_text(t.magnet());
                        }
                    },
                );
            }
            ui.add_space(8.0);
        });
        self.request_posters(&ctx, wanted_posters);
        if let Some(t) = to_download {
            self.start_download(&ctx, &t);
        }
        if let Some(t) = to_open {
            self.open_details(&ctx, t.name.clone(), Some(t));
        }
    }

    fn ui_downloads(&mut self, ui: &mut egui::Ui) {
        let p = Palette::of(ui);
        let ctx = ui.ctx().clone();

        ui.horizontal(|ui| {
            ui.label(RichText::new("Lưu tại").color(p.text_secondary));
            ui.label(
                RichText::new(self.output_dir.display().to_string())
                    .monospace()
                    .color(p.text),
            );
        });
        ui.add_space(10.0);

        if self.downloads.is_empty() {
            empty_state(
                ui,
                "📥",
                "Chưa có torrent nào",
                "Vào mục Tìm kiếm và bấm \"Tải\" ở một kết quả để bắt đầu.",
            );
            return;
        }

        let session = self.downloader.session();
        let mut remove_req = None;
        let mut to_open: Option<String> = None;
        let mut wanted_posters = Vec::new();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for d in &self.downloads {
                let color = state_color(&p, d.state);
                // Cả thẻ bấm được để xem chi tiết; các nút bên trong vẫn nhận click riêng.
                let card = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                    theme::card(ui).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (thumb, thumb_resp) =
                                ui.allocate_exact_size(egui::vec2(40.0, 60.0), egui::Sense::click());
                            let key = title_query(&d.name);
                            let state = key.as_ref().and_then(|k| self.posters.get(k));
                            draw_poster(ui, thumb, state, &p);
                            if thumb_resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Xem chi tiết phim")
                                .clicked()
                            {
                                to_open = Some(d.name.clone());
                            }
                            if let Some(k) = key.filter(|_| state.is_none()) {
                                wanted_posters.push(k);
                            }
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let w = (ui.available_width() - 80.0).max(80.0);
                                    ui.scope(|ui| {
                                        ui.set_max_width(w);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&d.name).font(theme::title_font(13.5)),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 2.0;
                                            if theme::icon_button(ui, "🗑", "Xoá khỏi danh sách").clicked() {
                                                remove_req = Some((d.id, d.name.clone()));
                                            }
                                            match d.state {
                                                State::Paused | State::Error => {
                                                    if theme::icon_button(ui, "▶", "Tiếp tục").clicked() {
                                                        self.run_action(
                                                            &ctx,
                                                            Downloader::resume(session.clone(), d.id),
                                                        );
                                                    }
                                                }
                                                _ => {
                                                    if theme::icon_button(ui, "⏸", "Tạm dừng").clicked() {
                                                        self.run_action(
                                                            &ctx,
                                                            Downloader::pause(session.clone(), d.id),
                                                        );
                                                    }
                                                }
                                            }
                                        },
                                    );
                                });
                                ui.add_space(2.0);
                                let bar = match d.state {
                                    State::Seeding => p.green,
                                    State::Paused => p.gray,
                                    State::Error => p.red,
                                    _ => p.accent,
                                };
                                theme::progress(ui, d.fraction(), bar);
                                ui.add_space(2.0);
                                ui.horizontal(|ui| {
                                    let small = |s: String| RichText::new(s).size(12.0).color(p.text_secondary);
                                    theme::status_dot(ui, color);
                                    ui.label(RichText::new(d.state.label()).size(12.0).color(color));
                                    ui.label(small(format!(
                                        "·  {} / {}  ({:.1}%)",
                                        human_size(d.progress_bytes),
                                        human_size(d.total_bytes),
                                        d.fraction() * 100.0
                                    )));
                                    ui.label(small(format!(
                                        "·  ↓ {:.2} MiB/s  ↑ {:.2} MiB/s",
                                        d.down_mbps, d.up_mbps
                                    )));
                                    ui.label(small(format!("·  {} peers", d.peers)));
                                    if let Some(eta) = &d.eta {
                                        ui.label(small(format!("·  còn {eta}")));
                                    }
                                });
                                if let Some(e) = &d.error {
                                    ui.label(RichText::new(e).size(12.0).color(p.red));
                                }
                            });
                        });
                    });
                });
                if card.response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    to_open = Some(d.name.clone());
                }
                ui.add_space(10.0);
            }
        });
        self.request_posters(&ctx, wanted_posters);
        if let Some(name) = to_open {
            self.open_details(&ctx, name, None);
        }
        if remove_req.is_some() {
            self.confirm_remove = remove_req;
        }
    }

    fn ui_confirm_remove(&mut self, ctx: &egui::Context) {
        let Some((id, name)) = self.confirm_remove.clone() else {
            return;
        };
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("confirm_remove"))
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                let p = Palette::of(ui);
                ui.set_width(300.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("🗑").size(34.0).color(p.red));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Xoá torrent này?").font(theme::title_font(15.0)));
                    ui.add_space(4.0);
                    ui.label(RichText::new(&name).size(12.0).color(p.text_secondary));
                    ui.add_space(16.0);

                    let session = self.downloader.session();
                    let full = egui::vec2(ui.available_width(), 28.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Xoá cả file đã tải")
                                    .color(Color32::WHITE)
                                    .font(theme::title_font(13.0)),
                            )
                            .fill(p.red)
                            .min_size(full),
                        )
                        .clicked()
                    {
                        self.run_action(ctx, Downloader::remove(session.clone(), id, true));
                        close = true;
                    }
                    if ui
                        .add(egui::Button::new("Chỉ xoá khỏi danh sách").min_size(full))
                        .clicked()
                    {
                        self.run_action(ctx, Downloader::remove(session, id, false));
                        close = true;
                    }
                    if ui.add(egui::Button::new("Huỷ").min_size(full)).clicked() {
                        close = true;
                    }
                });
            });
        if close || modal.should_close() {
            self.confirm_remove = None;
        }
    }

    fn ui_details(&mut self, ctx: &egui::Context) {
        let Some(view) = &self.detail_view else { return };
        const POSTER: egui::Vec2 = egui::vec2(200.0, 296.0);
        let state = view.key.as_ref().and_then(|k| self.details.get(k));
        let mut close = false;
        let mut download = false;
        let modal = egui::Modal::new(egui::Id::unique("movie_details"))
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                let p = Palette::of(ui);
                ui.set_width(640.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    // Poster lớn; chưa có thì dùng tạm ảnh nhỏ đã tải
                    let (rect, _) = ui.allocate_exact_size(POSTER, egui::Sense::hover());
                    match state {
                        Some(Details::Ready(_, Some(tex))) => {
                            draw_poster(ui, rect, Some(&Poster::Ready(tex.clone())), &p)
                        }
                        _ => {
                            let small = view.key.as_ref().and_then(|k| self.posters.get(k));
                            draw_poster(ui, rect, small, &p);
                            if matches!(state, Some(Details::Loading)) {
                                egui::Spinner::new()
                                    .size(22.0)
                                    .paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::vec2(22.0, 22.0)));
                            }
                        }
                    }

                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 6.0;
                        match state {
                            Some(Details::Ready(d, _)) => {
                                ui.add(egui::Label::new(RichText::new(&d.title).font(theme::title_font(20.0))).wrap());
                                let mut meta = Vec::new();
                                if !d.year.is_empty() {
                                    meta.push(d.year.clone());
                                }
                                meta.push(if d.is_series { "Phim bộ".into() } else { "Phim lẻ".into() });
                                if !d.runtime.is_empty() {
                                    meta.push(d.runtime.clone());
                                }
                                ui.horizontal_wrapped(|ui| {
                                    if !d.rating.is_empty() {
                                        ui.label(
                                            RichText::new(format!("⭐ {}", d.rating))
                                                .font(theme::title_font(13.0))
                                                .color(p.orange),
                                        );
                                        ui.label(RichText::new("·").color(p.text_tertiary));
                                    }
                                    ui.label(RichText::new(meta.join("  ·  ")).size(12.5).color(p.text_secondary));
                                });
                                if !d.genres.is_empty() {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        for g in &d.genres {
                                            tag(ui, g, &p);
                                        }
                                    });
                                }
                                ui.add_space(2.0);
                                if d.description.is_empty() {
                                    ui.label(RichText::new("Chưa có mô tả.").italics().color(p.text_secondary));
                                } else {
                                    egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                                        ui.add(egui::Label::new(RichText::new(&d.description).size(13.0)).wrap());
                                    });
                                }
                                ui.add_space(2.0);
                                info_row(ui, &p, "Đạo diễn", &d.director.join(", "));
                                info_row(ui, &p, "Diễn viên", &d.cast.join(", "));
                                info_row(ui, &p, "Giải thưởng", &d.awards);
                            }
                            Some(Details::Loading) => {
                                ui.label(RichText::new(&view.name).font(theme::title_font(16.0)));
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(RichText::new("Đang tải thông tin phim…").color(p.text_secondary));
                                });
                            }
                            Some(Details::Failed(e)) => {
                                ui.label(RichText::new(&view.name).font(theme::title_font(16.0)));
                                ui.label(RichText::new(format!("Không tải được thông tin: {e}")).color(p.red));
                            }
                            Some(Details::Missing) | None => {
                                ui.label(RichText::new(&view.name).font(theme::title_font(16.0)));
                                ui.label(
                                    RichText::new("Không tìm thấy thông tin phim này trên IMDb.")
                                        .color(p.text_secondary),
                                );
                            }
                        }
                    });
                });

                if let Some(t) = &view.torrent {
                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.label(RichText::new("TORRENT").font(theme::title_font(11.0)).color(p.text_secondary));
                    ui.add(egui::Label::new(RichText::new(&t.name).size(12.5)).wrap());
                    ui.horizontal_wrapped(|ui| {
                        let small = |s: String| RichText::new(s).size(12.0).color(p.text_secondary);
                        ui.label(small(human_size(t.size)));
                        ui.label(
                            RichText::new(format!("·  {} seed", t.seeders))
                                .size(12.0)
                                .color(seed_color(&p, t.seeders)),
                        );
                        ui.label(small(format!("·  {} leech", t.leechers)));
                        if !t.username.is_empty() {
                            ui.label(small(format!("·  {}", t.username)));
                        }
                        if t.added > 0 {
                            ui.label(small(format!("·  {}", format_date(t.added))));
                        }
                    });
                }

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn = |text: &str| egui::Button::new(RichText::new(text).font(theme::title_font(13.0))).min_size(egui::vec2(0.0, 28.0));
                        if let Some(t) = &view.torrent {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("⬇ Tải").color(Color32::WHITE).font(theme::title_font(13.0)),
                                    )
                                    .fill(p.accent)
                                    .min_size(egui::vec2(80.0, 28.0)),
                                )
                                .clicked()
                            {
                                download = true;
                                close = true;
                            }
                            if ui.add(btn("🧲 Copy magnet")).clicked() {
                                ui.ctx().copy_text(t.magnet());
                            }
                            if ui.add(btn("Trang torrent")).clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(t.page_url()));
                            }
                        }
                        if let Some(Details::Ready(d, _)) = state
                            && ui.add(btn("IMDb")).clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(d.imdb_url()));
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            if ui.add(btn("Đóng")).clicked() {
                                close = true;
                            }
                        });
                    });
                });
            });
        if close || modal.should_close() {
            let view = self.detail_view.take();
            if download && let Some(t) = view.and_then(|v| v.torrent) {
                self.start_download(ctx, &t);
            }
        }
    }

    fn ui_about(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("about"))
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                let p = Palette::of(ui);
                ui.set_width(300.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("🎞").size(40.0).color(p.accent));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Movie Torrent").font(theme::title_font(17.0)));
                    ui.label(
                        RichText::new(format!("Phiên bản {}", env!("CARGO_PKG_VERSION")))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add_space(10.0);
                    ui.label(RichText::new(env!("CARGO_PKG_DESCRIPTION")).size(13.0));
                    ui.add_space(12.0);
                });

                let row = |ui: &mut egui::Ui, k: &str, v: &str| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(k).size(12.0).color(p.text_secondary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(v).size(12.0)).truncate());
                        });
                    });
                };
                row(ui, "Nguồn tìm kiếm", "apibay.org");
                row(ui, "Engine tải", "librqbit");
                row(ui, "Giao diện", "egui / eframe");
                row(ui, "Thư mục lưu", &self.output_dir.display().to_string());

                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    let full = egui::vec2(ui.available_width(), 28.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Mở thư mục tải").font(theme::title_font(13.0)),
                            )
                            .min_size(full),
                        )
                        .clicked()
                    {
                        let _ = std::process::Command::new("xdg-open").arg(&self.output_dir).spawn();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Đóng")
                                    .color(Color32::WHITE)
                                    .font(theme::title_font(13.0)),
                            )
                            .fill(p.accent)
                            .min_size(full),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        if close || modal.should_close() {
            self.show_about = false;
        }
    }
}

fn modal_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::new()
        .fill(if ctx.global_style().visuals.dark_mode {
            Palette::DARK.card
        } else {
            Palette::LIGHT.card
        })
        .corner_radius(14)
        .inner_margin(egui::Margin::same(22))
        .shadow(egui::Shadow {
            offset: [0, 16],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(80),
        })
}

impl eframe::App for MovieApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self) {
        // Dừng session torrent (lưu fastresume, đóng kết nối) nhưng không chờ quá lâu.
        let session = self.downloader.session();
        self.handle.block_on(async {
            let _ = tokio::time::timeout(Duration::from_secs(3), session.stop()).await;
        });
        // Drop Runtime mặc định chờ mọi task blocking kết thúc -> treo cửa sổ.
        // Tắt ở chế độ nền để thoát ngay.
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_messages(ctx);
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
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        theme::paint_window(ui, maximized);
        let p = Palette::of(ui);

        egui::Panel::left("sidebar")
            .exact_size(SIDEBAR_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 10,
                right: 10,
                top: 16,
                bottom: 14,
            }))
            .show(ui, |ui| self.ui_sidebar(ui, maximized));

        egui::Panel::top("toolbar")
            .exact_size(TOOLBAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(20, 0)))
            .show(ui, |ui| self.ui_toolbar(ui, maximized));

        egui::Panel::bottom("status")
            .exact_size(26.0)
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
                        egui::Label::new(RichText::new(&self.status).size(11.5).color(p.text_secondary))
                            .truncate(),
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(20, 14)))
            .show(ui, |ui| match self.tab {
                Tab::Search => self.ui_search(ui),
                Tab::Downloads => self.ui_downloads(ui),
            });

        self.ui_confirm_remove(&ctx);
        self.ui_about(&ctx);
        self.ui_details(&ctx);
        theme::resize_edges(&ctx, maximized);
    }
}

fn empty_state(ui: &mut egui::Ui, icon: &str, title: &str, subtitle: &str) {
    let p = Palette::of(ui);
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.28).max(20.0));
        ui.label(RichText::new(icon).size(46.0).color(p.text_tertiary));
        ui.add_space(8.0);
        ui.label(RichText::new(title).font(theme::title_font(17.0)).color(p.text));
        ui.add_space(2.0);
        ui.set_max_width(360.0);
        ui.label(RichText::new(subtitle).color(p.text_secondary));
    });
}

fn seed_color(p: &Palette, n: u64) -> Color32 {
    match n {
        0..=4 => p.red,
        5..=49 => p.orange,
        _ => p.green,
    }
}

fn state_color(p: &Palette, s: State) -> Color32 {
    match s {
        State::Downloading => p.accent,
        State::Seeding => p.green,
        State::Paused => p.gray,
        State::Error => p.red,
        State::Initializing => p.orange,
    }
}

/// Giải mã JPEG/PNG thành ảnh cho egui.
fn decode_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

/// Vẽ poster vào `rect`; chưa có ảnh thì vẽ khung giữ chỗ.
fn draw_poster(ui: &egui::Ui, rect: egui::Rect, state: Option<&Poster>, p: &Palette) {
    match state {
        Some(Poster::Ready(tex)) => {
            egui::Image::new(tex)
                .fit_to_exact_size(rect.size())
                .corner_radius(4)
                .paint_at(ui, rect);
            ui.painter()
                .rect_stroke(rect, 4, Stroke::new(1.0, p.separator), egui::StrokeKind::Inside);
        }
        _ => {
            ui.painter().rect_filled(rect, 4, p.row_alt);
            ui.painter()
                .rect_stroke(rect, 4, Stroke::new(1.0, p.separator), egui::StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "🎞",
                egui::FontId::proportional(rect.width() * 0.45),
                p.text_tertiary,
            );
        }
    }
}

/// Nhãn thể loại dạng viên thuốc.
fn tag(ui: &mut egui::Ui, text: &str, p: &Palette) {
    egui::Frame::new()
        .fill(p.accent.gamma_multiply(0.14))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(p.accent));
        });
}

/// Một dòng "Nhãn   giá trị" trong hộp thoại chi tiết; bỏ qua nếu trống.
fn info_row(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str) {
    if value.is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(78.0, 16.0), egui::Sense::hover());
        ui.painter().text(
            rect.left_top(),
            egui::Align2::LEFT_TOP,
            label,
            egui::FontId::proportional(12.0),
            p.text_secondary,
        );
        ui.add(egui::Label::new(RichText::new(value).size(12.0)).wrap());
    });
}

/// Unix timestamp -> "dd/mm/yyyy" (UTC).
fn format_date(ts: u64) -> String {
    // Thuật toán civil-from-days của Howard Hinnant.
    let z = (ts / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{d:02}/{m:02}/{y}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn format_date_utc() {
        assert_eq!(super::format_date(0), "01/01/1970");
        assert_eq!(super::format_date(1_712_378_383), "06/04/2024");
        assert_eq!(super::format_date(951_782_400), "29/02/2000");
    }
}
