//! Vùng cuộn dọc. Trên màn hình cảm ứng, sau khi nhả tay danh sách trôi theo đà như `OverScroller`
//! của Android.
//!
//! Không dùng đà có sẵn của egui vì nó lấy vận tốc trung bình 100 ms nên vuốt nhanh trôi quá ngắn,
//! và bằng 0 khi máy vẽ dưới khoảng 30 khung hình/giây. egui cũng bỏ mất đoạn vuốt nằm cùng khung hình
//! với lúc nhả tay, nên cú vuốt rất nhanh có khi không cuộn gì.

use eframe::egui::{self, scroll_area::DragScroll, scroll_area::ScrollSource, Event, ScrollArea, Sense};

/// Vận tốc lúc nhả tay được đo trên quãng cuối này (giây).
const VELOCITY_WINDOW: f64 = 0.04;
/// Ngón tay đứng yên lâu hơn mức này rồi mới nhả thì không trôi (giây).
const STOPPED_AFTER: f64 = 0.04;
/// Giới hạn vận tốc của Android (`ViewConfiguration`), dp/giây.
const MIN_VELOCITY: f32 = 50.0;
const MAX_VELOCITY: f32 = 8000.0;
/// Ngón tay đi xa hơn mức này là vuốt, không phải bấm (bằng ngưỡng của egui).
const MIN_DRAG: f32 = 6.0;

/// Đang trôi theo đà.
#[derive(Clone, Copy)]
struct Fling {
    start_time: f64,
    start_offset: f32,
    velocity: f32,
}

#[derive(Clone, Default)]
struct Touch {
    /// (thời điểm, vị trí y) của ngón tay trong lần chạm hiện tại.
    samples: Vec<(f64, f32)>,
    fling: Option<Fling>,
    /// Vị trí cuộn cần đặt ở khung hình sau, để bù đoạn vuốt egui bỏ mất.
    pending_offset: Option<f32>,
    /// Lần chạm hiện tại bắt đầu trong vùng cuộn này.
    inside: bool,
    /// Lần chạm hiện tại dùng để dừng danh sách đang trôi, không phải để bấm.
    caught: bool,
}

/// Như `area.show(ui, content)`. `salt` phải khác nhau giữa các vùng cuộn trong cùng một `ui`.
/// `touch`: cuộn kiểu Android.
pub fn show<R>(
    area: ScrollArea,
    salt: &str,
    touch: bool,
    ui: &mut egui::Ui,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let mut area = area.id_salt(salt);
    if !touch {
        return area.show(ui, content).inner;
    }

    let id = ui.scope_id().with(("touch_scroll", salt));
    let mut state: Touch = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let (now, dt, pressed, down, y) = ui.input(|i| {
        let y = i.events.iter().rev().find_map(|e| match e {
            Event::PointerMoved(pos) => Some(pos.y),
            _ => None,
        });
        (i.time, f64::from(i.stable_dt), i.pointer.any_pressed(), i.pointer.any_down(), y)
    });

    if pressed {
        state.samples.clear();
        state.caught = state.fling.take().is_some();
    }
    let previous_y = state.samples.last().map(|s| s.1);
    if let Some(y) = y {
        state.samples.push((now, y));
        state.samples.retain(|s| now - s.0 < 0.5);
    }
    if let Some(offset) = state.pending_offset.take() {
        area = area.vertical_scroll_offset(offset);
    }
    if let Some(f) = state.fling {
        area = area.vertical_scroll_offset(f.start_offset + fling_position(f.velocity, (now - f.start_time) as f32));
    }

    // Tắt đà của egui. Kéo luôn bật: mặc định egui chỉ nhận ra màn hình cảm ứng sau lần chạm đầu.
    let kinetic = ui.spacing().scroll.kinetic;
    ui.spacing_mut().scroll.kinetic.decay_time = 0.0;
    let out = area
        .scroll_source(ScrollSource { drag: DragScroll::Always, ..Default::default() })
        .show(ui, |ui| {
            ui.spacing_mut().scroll.kinetic = kinetic;
            content(ui)
        });
    ui.spacing_mut().scroll.kinetic = kinetic;

    if state.fling.is_some() || state.caught {
        // Lớp phủ nhận cú chạm để dừng, nếu không sẽ bấm nhầm vào dòng bên dưới.
        ui.interact(out.inner_rect, id.with("catch"), Sense::CLICK);
    }
    if !down && !pressed {
        state.caught = false;
    }

    let offset = out.state.unclamped_offset().y;
    let max_offset = (out.content_size.y - out.inner_rect.height()).max(0.0);
    if pressed && down {
        let press = ui.input(|i| i.pointer.press_origin());
        state.inside = press
            .is_some_and(|pos| out.inner_rect.contains(pos) && ui.ctx().layer_id_at(pos) == Some(ui.layer_id()));
    }
    let released = ui.input(|i| i.pointer.any_released());
    // Đoạn vuốt mà egui chưa cộng vào vị trí cuộn. Ngón tay đi lên thì danh sách cuộn xuống.
    let missed = if !released {
        None
    } else if ui.ctx().drag_stopped_id() == Some(out.id.with("area")) {
        Some(previous_y.zip(y).map_or(0.0, |(from, to)| from - to))
    } else if state.inside && ui.ctx().drag_stopped_id().is_none() {
        // Vuốt nhanh tới mức egui chưa kịp nhận ra là đang kéo.
        let moved = state.samples.first().zip(state.samples.last()).map_or(0.0, |(from, to)| from.1 - to.1);
        Some(moved).filter(|m| m.abs() > MIN_DRAG)
    } else {
        None
    };
    if let Some(missed) = missed.filter(|_| (0.0..=max_offset).contains(&offset)) {
        let start_offset = (offset + missed).clamp(0.0, max_offset);
        state.pending_offset = Some(start_offset);
        let velocity = -release_velocity(&state.samples, now, dt);
        if velocity.abs() >= MIN_VELOCITY {
            state.fling =
                Some(Fling { start_time: now, start_offset, velocity: velocity.clamp(-MAX_VELOCITY, MAX_VELOCITY) });
        }
        ui.ctx().request_repaint();
    }
    if released {
        state.inside = false;
    }
    if let Some(f) = state.fling {
        let at_edge = if f.velocity > 0.0 { offset >= max_offset } else { offset <= 0.0 };
        if at_edge || now - f.start_time >= f64::from(fling_duration(f.velocity)) {
            state.fling = None;
        }
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, state));
    out.inner
}

/// Vận tốc ngón tay (điểm/giây) lúc nhả, `dt` là độ dài một khung hình.
fn release_velocity(samples: &[(f64, f32)], now: f64, dt: f64) -> f32 {
    let Some(&(last_time, last_y)) = samples.last() else {
        return 0.0;
    };
    // Máy vẽ chậm thì các mẫu thưa hơn, phải nới ngưỡng theo.
    if now - last_time > STOPPED_AFTER.max(2.5 * dt.min(0.1)) {
        return 0.0;
    }
    // Mẫu gần nhất đã cách mẫu cuối đủ xa; vuốt quá ngắn thì lấy mẫu đầu tiên.
    let first = samples.iter().rev().find(|s| last_time - s.0 >= VELOCITY_WINDOW).or(samples.first());
    match first {
        Some(&(time, y)) if last_time > time => (last_y - y) / (last_time - time) as f32,
        _ => 0.0,
    }
}

// ---------------------------------------------------------------- đường cong của Android

// Các hằng số và công thức lấy từ android.widget.OverScroller.
const INFLEXION: f32 = 0.35;
/// Ma sát so với Android; nhỏ hơn thì trôi xa và lâu hơn. 0,53 cho quãng trôi dài hơn khoảng 60%.
const FRICTION_SCALE: f32 = 0.53;
/// `ViewConfiguration.getScrollFriction()` × hệ số vật lý ở 160 dpi, để tính thẳng bằng dp.
const FRICTION: f32 = FRICTION_SCALE * 0.015 * 9.80665 * 39.37 * 160.0 * 0.84;

fn deceleration_rate() -> f32 {
    0.78_f32.ln() / 0.9_f32.ln()
}

fn deceleration(velocity: f32) -> f32 {
    (INFLEXION * velocity.abs() / FRICTION).ln()
}

/// Tổng quãng trôi (dp), luôn dương.
fn fling_distance(velocity: f32) -> f32 {
    let rate = deceleration_rate();
    FRICTION * (rate / (rate - 1.0) * deceleration(velocity)).exp()
}

/// Thời gian trôi (giây).
fn fling_duration(velocity: f32) -> f32 {
    (deceleration(velocity) / (deceleration_rate() - 1.0)).exp()
}

/// Quãng đã trôi sau `t` giây, cùng dấu với `velocity`.
fn fling_position(velocity: f32, t: f32) -> f32 {
    let progress = (t / fling_duration(velocity)).clamp(0.0, 1.0);
    // Đường cong cho dưới dạng tham số x: tìm x ứng với thời điểm này rồi tính vị trí.
    let curve = |x: f32, a: f32, b: f32| 3.0 * x * (1.0 - x) * ((1.0 - x) * a + x * b) + x * x * x;
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..20 {
        let mid = (low + high) / 2.0;
        if curve(mid, 0.5 * INFLEXION, INFLEXION) < progress {
            low = mid;
        } else {
            high = mid;
        }
    }
    let position = if progress >= 1.0 { 1.0 } else { curve(high, 0.5, 1.0) };
    position * fling_distance(velocity).copysign(velocity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase};

    /// Một danh sách dài chạy không cần cửa sổ, điều khiển bằng ngón tay giả.
    struct Phone {
        ctx: egui::Context,
        time: f64,
        dt: f32,
        top: f32,
        clicks: usize,
    }

    impl Phone {
        fn new(fps: f32) -> Self {
            let mut phone =
                Self { ctx: egui::Context::default(), time: 0.0, dt: 1.0 / fps, top: 0.0, clicks: 0 };
            phone.wait(0.2);
            phone
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += f64::from(self.dt);
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 800.0))),
                time: Some(self.time),
                predicted_dt: self.dt,
                events,
                ..Default::default()
            };
            let (top, clicks) = (&mut self.top, &mut self.clicks);
            let mut out = self.ctx.run_ui(input, |ui| {
                let origin = ui.cursor().top();
                show(ScrollArea::vertical().auto_shrink(false), "test", true, ui, |ui| {
                    *top = origin - ui.cursor().top();
                    for _ in 0..400 {
                        let (_, row) = ui.allocate_exact_size(vec2(380.0, 88.0), Sense::click());
                        *clicks += usize::from(row.clicked());
                    }
                });
            });
            out.textures_delta.clear();
        }

        fn wait(&mut self, seconds: f32) {
            for _ in 0..(seconds / self.dt).ceil() as usize {
                self.frame(vec![]);
            }
        }

        fn touch(&mut self, y: f32, phase: TouchPhase) {
            let pos = pos2(200.0, y);
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let mut events =
                vec![Event::Touch { device_id: TouchDeviceId(1), id: TouchId(1), phase, pos, force: None }];
            match phase {
                TouchPhase::Start => events.extend([Event::PointerMoved(pos), button(true)]),
                TouchPhase::Move => events.push(Event::PointerMoved(pos)),
                TouchPhase::End | TouchPhase::Cancel => events.extend([button(false), Event::PointerGone]),
            }
            self.frame(events);
        }

        /// Vuốt lên `length` trong `seconds` giây, giữ yên `hold` giây rồi nhả.
        fn swipe(&mut self, length: f32, seconds: f32, hold: f32) {
            self.touch(700.0, TouchPhase::Start);
            let steps = (seconds / self.dt).round().max(1.0);
            for i in 1..=steps as usize {
                self.touch(700.0 - length * i as f32 / steps, TouchPhase::Move);
            }
            self.wait(hold);
            self.touch(700.0 - length, TouchPhase::End);
        }
    }

    #[test]
    fn follows_android_fling_curve_but_longer() {
        // 267 và 3178 là quãng trôi của Android.
        assert!((fling_distance(1200.0) / 267.0 - 1.6).abs() < 0.02);
        assert!((fling_distance(5000.0) / 3178.0 - 1.6).abs() < 0.02);
        let v = 3000.0;
        assert!(fling_position(v, 0.0).abs() < 1.0);
        assert!((fling_position(v, 60.0) - fling_distance(v)).abs() < 0.1);
        assert_eq!(fling_position(-v, 60.0), -fling_position(v, 60.0));
        // Lúc bắt đầu trôi phải nối tiếp tốc độ ngón tay, không giật.
        let initial = fling_position(v, 0.01) / 0.01;
        assert!((initial / v - 1.0).abs() < 0.15, "{initial}");
    }

    #[test]
    fn fast_swipe_travels_the_same_at_any_frame_rate() {
        for fps in [120.0, 60.0, 30.0, 20.0] {
            // Cú vuốt đầu tiên từ lúc mở app cũng phải có tác dụng.
            let mut phone = Phone::new(fps);
            phone.swipe(400.0, 0.1, 0.0);
            let released_at = phone.top;
            phone.wait(5.0);
            let coast = phone.top - released_at;
            let expected = fling_distance(4000.0);
            assert!((coast / expected - 1.0).abs() < 0.15, "{fps} fps: {coast}, cần {expected}");
        }
    }

    #[test]
    fn swipe_shorter_than_two_frames_still_scrolls() {
        // Máy bị khựng: đoạn vuốt và lúc nhả tay tới cùng một khung hình.
        let mut phone = Phone::new(10.0);
        phone.touch(700.0, TouchPhase::Start);
        let pos = pos2(200.0, 500.0);
        phone.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Default::default() },
            Event::PointerGone,
        ]);
        phone.wait(5.0);
        let expected = 200.0 + fling_distance(2000.0);
        assert!((phone.top / expected - 1.0).abs() < 0.15, "{}, cần {expected}", phone.top);
        assert_eq!(phone.clicks, 0);
    }

    #[test]
    fn holding_before_release_does_not_fling() {
        let mut phone = Phone::new(60.0);
        phone.swipe(400.0, 0.1, 0.2);
        let released_at = phone.top;
        assert!(released_at > 350.0, "{released_at}");
        phone.wait(1.0);
        assert!((phone.top - released_at).abs() < 1.0);
    }

    #[test]
    fn touching_a_moving_list_stops_it_without_clicking() {
        let mut phone = Phone::new(60.0);
        phone.swipe(400.0, 0.1, 0.0);
        phone.wait(0.2);
        phone.touch(300.0, TouchPhase::Start);
        let stopped_at = phone.top;
        phone.touch(300.0, TouchPhase::End);
        phone.wait(1.0);
        assert!((phone.top - stopped_at).abs() < 1.0);
        assert_eq!(phone.clicks, 0);

        // Danh sách đã đứng yên thì chạm là bấm.
        phone.touch(300.0, TouchPhase::Start);
        phone.touch(300.0, TouchPhase::End);
        phone.wait(0.1);
        assert_eq!(phone.clicks, 1);
    }

    #[test]
    fn can_swipe_again_while_moving() {
        let mut phone = Phone::new(60.0);
        phone.swipe(400.0, 0.1, 0.0);
        phone.wait(0.2);
        let before = phone.top;
        phone.swipe(400.0, 0.1, 0.0);
        assert!(phone.top - before > 350.0, "{}", phone.top - before);
        let released_at = phone.top;
        phone.wait(5.0);
        assert!(phone.top - released_at > 1500.0, "{}", phone.top - released_at);
        assert_eq!(phone.clicks, 0);
    }

    #[test]
    fn stops_at_the_end() {
        let mut phone = Phone::new(60.0);
        for _ in 0..15 {
            phone.swipe(500.0, 0.06, 0.0);
            phone.wait(2.0);
        }
        let end = phone.top;
        phone.swipe(500.0, 0.06, 0.0);
        phone.wait(2.0);
        assert!((phone.top - end).abs() < 1.0 && end > 30_000.0, "{end} -> {}", phone.top);
    }
}
