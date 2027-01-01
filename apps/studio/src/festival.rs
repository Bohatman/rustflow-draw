use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2};

/// Famous global & regional festivals with custom vector particle effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FestivalKind {
    NewYear,
    LunarNewYear,
    Valentines,
    Songkran,
    Halloween,
    LoyKrathong,
    Christmas,
}

impl FestivalKind {
    pub const ALL: &'static [FestivalKind] = &[
        FestivalKind::NewYear,
        FestivalKind::LunarNewYear,
        FestivalKind::Valentines,
        FestivalKind::Songkran,
        FestivalKind::Halloween,
        FestivalKind::LoyKrathong,
        FestivalKind::Christmas,
    ];

    pub fn storage_id(self) -> &'static str {
        match self {
            Self::NewYear => "new_year",
            Self::LunarNewYear => "lunar_new_year",
            Self::Valentines => "valentines",
            Self::Songkran => "songkran",
            Self::Halloween => "halloween",
            Self::LoyKrathong => "loy_krathong",
            Self::Christmas => "christmas",
        }
    }

    pub fn menu_label(self) -> &'static str {
        match self {
            Self::NewYear => "New Year (Fireworks & Confetti)",
            Self::LunarNewYear => "Lunar New Year (Red Lanterns)",
            Self::Valentines => "Valentine's Day (Floating Hearts)",
            Self::Songkran => "Songkran (Water & Jasmine)",
            Self::Halloween => "Halloween (Bats & Embers)",
            Self::LoyKrathong => "Loy Krathong (Sky Lanterns)",
            Self::Christmas => "Christmas (Snowflakes)",
        }
    }

    pub fn greeting(self, year: i32) -> String {
        match self {
            Self::NewYear => format!("Happy New Year {year}!"),
            Self::LunarNewYear => "Happy Lunar New Year!".to_string(),
            Self::Valentines => "Happy Valentine's Day!".to_string(),
            Self::Songkran => "Happy Songkran!".to_string(),
            Self::Halloween => "Happy Halloween!".to_string(),
            Self::LoyKrathong => "Happy Loy Krathong!".to_string(),
            Self::Christmas => "Merry Christmas!".to_string(),
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::NewYear => "Wishing you crisp architectures & smooth flows all year",
            Self::LunarNewYear => "Prosperity, good fortune & bug-free deployments",
            Self::Valentines => "Built with love in 100% Rust",
            Self::Songkran => "Refreshing new beginnings & cool systems",
            Self::Halloween => "No spooky outages tonight",
            Self::LoyKrathong => "Floating wishes & glowing ideas",
            Self::Christmas => "Warm holiday wishes from Bohat Draw",
        }
    }

    pub fn accent(self) -> Color32 {
        match self {
            Self::NewYear => Color32::from_rgb(250, 204, 21),      // Gold
            Self::LunarNewYear => Color32::from_rgb(239, 68, 68),  // Festival Red
            Self::Valentines => Color32::from_rgb(244, 63, 94),    // Rose
            Self::Songkran => Color32::from_rgb(14, 165, 233),     // Sky Cyan
            Self::Halloween => Color32::from_rgb(249, 115, 22),    // Pumpkin Orange
            Self::LoyKrathong => Color32::from_rgb(245, 158, 11),  // Warm Lantern Amber
            Self::Christmas => Color32::from_rgb(56, 189, 248),    // Frost Blue
        }
    }
}

#[derive(Debug, Clone)]
pub struct FestivalEffectState {
    pub active: Option<FestivalKind>,
    pub year: i32,
    pub elapsed: f32,
    pub duration: f32,
    pub dismissed: bool,
    pub marked_seen: bool,
}

impl FestivalEffectState {
    pub fn new_for_today() -> Self {
        let (year, month, day) = current_local_ymd();
        let display_year = if month == 12 && day == 31 { year + 1 } else { year };
        let active = detect_festival(year, month, day)
            .filter(|&kind| !has_seen_festival(kind, display_year));
        Self {
            active,
            year: display_year,
            elapsed: 0.0,
            duration: 13.0,
            dismissed: false,
            marked_seen: false,
        }
    }

    pub fn trigger(&mut self, kind: FestivalKind) {
        let (year, month, day) = current_local_ymd();
        self.year = if month == 12 && day == 31 { year + 1 } else { year };
        self.active = Some(kind);
        self.elapsed = 0.0;
        self.duration = 13.0;
        self.dismissed = false;
        self.marked_seen = true;
    }

    pub fn is_playing(&self) -> bool {
        self.active.is_some() && !self.dismissed && self.elapsed < self.duration
    }
}

fn festival_seen_key(kind: FestivalKind, year: i32) -> String {
    format!("bohat_festival_seen_v1:{}:{year}", kind.storage_id())
}

#[cfg(target_arch = "wasm32")]
fn has_seen_festival(kind: FestivalKind, year: i32) -> bool {
    let key = festival_seen_key(kind, year);
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(&key).ok().flatten())
        .is_some_and(|v| v == "1")
}

#[cfg(target_arch = "wasm32")]
fn mark_festival_seen(kind: FestivalKind, year: i32) {
    let key = festival_seen_key(kind, year);
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item(&key, "1");
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn native_seen_file_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(std::path::PathBuf::from(home).join(".bohat-draw").join("festival_seen.txt"))
}

#[cfg(not(target_arch = "wasm32"))]
fn has_seen_festival(kind: FestivalKind, year: i32) -> bool {
    let key = festival_seen_key(kind, year);
    let Some(path) = native_seen_file_path() else {
        return false;
    };
    std::fs::read_to_string(path)
        .map(|content| content.lines().any(|line| line.trim() == key))
        .unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
fn mark_festival_seen(kind: FestivalKind, year: i32) {
    let key = festival_seen_key(kind, year);
    let Some(path) = native_seen_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    if existing.lines().any(|line| line.trim() == key) {
        return;
    }
    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(&key);
    updated.push('\n');
    let _ = std::fs::write(&path, updated);
}

/// Detect famous festivals for a given `(year, month, day)`.
pub fn detect_festival(year: i32, month: u32, day: u32) -> Option<FestivalKind> {
    // New Year: Dec 31 – Jan 3
    if (month == 12 && day == 31) || (month == 1 && day <= 3) {
        return Some(FestivalKind::NewYear);
    }
    // Valentine's Day: Feb 14
    if month == 2 && day == 14 {
        return Some(FestivalKind::Valentines);
    }
    // Songkran (Thai New Year): Apr 13 – Apr 15
    if month == 4 && (13..=15).contains(&day) {
        return Some(FestivalKind::Songkran);
    }
    // Halloween: Oct 30 – Oct 31
    if month == 10 && (30..=31).contains(&day) {
        return Some(FestivalKind::Halloween);
    }
    // Christmas: Dec 24 – Dec 26
    if month == 12 && (24..=26).contains(&day) {
        return Some(FestivalKind::Christmas);
    }
    // Lunar New Year (3-day celebration window, 2025–2035)
    const LUNAR_NEW_YEARS: &[(i32, u32, u32)] = &[
        (2025, 1, 29),
        (2026, 2, 17),
        (2027, 2, 6),
        (2028, 1, 26),
        (2029, 2, 13),
        (2030, 2, 3),
        (2031, 1, 23),
        (2032, 2, 11),
        (2033, 1, 31),
        (2034, 2, 19),
        (2035, 2, 8),
    ];
    for &(y, m, d) in LUNAR_NEW_YEARS {
        if year == y && is_within_days(year, month, day, m, d, 0, 2) {
            return Some(FestivalKind::LunarNewYear);
        }
    }
    // Loy Krathong (full moon of 12th Thai lunar month, 2025–2035)
    const LOY_KRATHONG: &[(i32, u32, u32)] = &[
        (2025, 11, 5),
        (2026, 11, 24),
        (2027, 11, 13),
        (2028, 11, 2),
        (2029, 11, 20),
        (2030, 11, 9),
        (2031, 11, 28),
        (2032, 11, 17),
        (2033, 11, 6),
        (2034, 11, 25),
        (2035, 11, 14),
    ];
    for &(y, m, d) in LOY_KRATHONG {
        if year == y && is_within_days(year, month, day, m, d, 0, 1) {
            return Some(FestivalKind::LoyKrathong);
        }
    }
    None
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn day_of_year(year: i32, month: u32, day: u32) -> i32 {
    let mut sum = day as i32;
    for m in 1..month {
        sum += days_in_month(year, m) as i32;
    }
    sum
}

fn is_within_days(year: i32, m: u32, d: u32, tm: u32, td: u32, before: i32, after: i32) -> bool {
    let diff = day_of_year(year, m, d) - day_of_year(year, tm, td);
    diff >= -before && diff <= after
}

#[cfg(target_arch = "wasm32")]
fn current_local_ymd() -> (i32, u32, u32) {
    let now = js_sys::Date::new_0();
    (
        now.get_full_year() as i32,
        now.get_month() + 1,
        now.get_date(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn current_local_ymd() -> (i32, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // Civil date from Unix days (Howard Hinnant's algorithm)
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32, d as u32)
}

/// Deterministic fast hash in `[0.0, 1.0)` for smooth stateless particle choreography.
#[inline]
fn hash01(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0
}

#[inline]
fn with_alpha(c: Color32, a: f32) -> Color32 {
    let alpha = ((c.a() as f32) * a.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Render click-through festival particles + sleek top-center greeting pill.
pub fn render_festival_overlay(
    ctx: &egui::Context,
    state: &mut FestivalEffectState,
    dt: f32,
    embed_mode: bool,
) {
    if embed_mode || !state.is_playing() {
        return;
    }
    let Some(kind) = state.active else {
        return;
    };

    if !state.marked_seen {
        state.marked_seen = true;
        mark_festival_seen(kind, state.year);
    }

    state.elapsed += dt.clamp(0.0, 0.05);
    if state.elapsed >= state.duration {
        return;
    }

    let t = state.elapsed;
    let fade_in = (t / 0.7).clamp(0.0, 1.0);
    let fade_out = ((state.duration - t) / 2.2).clamp(0.0, 1.0);
    let master_alpha = fade_in * fade_out;

    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("bohat_festival_particles"),
    ));

    match kind {
        FestivalKind::NewYear => paint_fireworks_and_confetti(&painter, screen, t, master_alpha),
        FestivalKind::LunarNewYear => paint_lanterns(&painter, screen, t, master_alpha, true),
        FestivalKind::LoyKrathong => paint_lanterns(&painter, screen, t, master_alpha, false),
        FestivalKind::Christmas => paint_snowflakes(&painter, screen, t, master_alpha),
        FestivalKind::Valentines => paint_hearts(&painter, screen, t, master_alpha),
        FestivalKind::Songkran => paint_songkran(&painter, screen, t, master_alpha),
        FestivalKind::Halloween => paint_halloween(&painter, screen, t, master_alpha),
    }

    // Floating top-center greeting pill (interactive dismiss + replay)
    let pill_alpha = (t / 0.5).clamp(0.0, 1.0) * ((state.duration - t) / 1.5).clamp(0.0, 1.0);
    if pill_alpha > 0.04 {
        let accent = kind.accent();
        egui::Area::new(egui::Id::new("bohat_festival_banner"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 56.0))
            .interactable(true)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(with_alpha(Color32::from_rgb(15, 23, 42), 0.90 * pill_alpha))
                    .stroke(Stroke::new(1.5_f32, with_alpha(accent, 0.85 * pill_alpha)))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 0,
                        color: Color32::from_black_alpha((70.0 * pill_alpha) as u8),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
                            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                            paint_festival_badge_icon(ui.painter(), icon_rect, kind, accent, pill_alpha);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                                ui.label(
                                    RichText::new(kind.greeting(state.year))
                                        .size(13.5)
                                        .strong()
                                        .color(with_alpha(Color32::WHITE, pill_alpha)),
                                );
                                ui.label(
                                    RichText::new(kind.subtitle())
                                        .size(10.5)
                                        .color(with_alpha(Color32::from_rgb(203, 213, 225), pill_alpha)),
                                );
                            });
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("x")
                                            .size(11.0)
                                            .strong()
                                            .color(with_alpha(Color32::from_rgb(148, 163, 184), pill_alpha)),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Dismiss greeting")
                                .clicked()
                            {
                                state.dismissed = true;
                            }
                        });
                    });
            });
    }

    ctx.request_repaint();
}

fn paint_festival_badge_icon(
    painter: &egui::Painter,
    rect: Rect,
    kind: FestivalKind,
    accent: Color32,
    alpha: f32,
) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.44;
    let col = with_alpha(accent, alpha);
    match kind {
        FestivalKind::NewYear => {
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let inner = c + Vec2::angled(ang) * (r * 0.3);
                let outer = c + Vec2::angled(ang) * r;
                painter.line_segment([inner, outer], Stroke::new(1.8_f32, col));
            }
            painter.circle_filled(c, r * 0.25, with_alpha(Color32::WHITE, alpha));
        }
        FestivalKind::LunarNewYear | FestivalKind::LoyKrathong => {
            let body = Rect::from_center_size(c, Vec2::new(r * 1.35, r * 1.65));
            painter.rect_filled(body, 5.0, col);
            painter.circle_filled(c + Vec2::new(0.0, r * 0.15), r * 0.32, with_alpha(Color32::from_rgb(254, 240, 138), alpha));
            painter.line_segment(
                [Pos2::new(c.x, body.max.y), Pos2::new(c.x, body.max.y + 3.5)],
                Stroke::new(1.5_f32, with_alpha(Color32::from_rgb(250, 204, 21), alpha)),
            );
        }
        FestivalKind::Christmas => {
            for i in 0..6 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_3;
                let p = c + Vec2::angled(ang) * r;
                painter.line_segment([c, p], Stroke::new(1.6_f32, col));
            }
            painter.circle_filled(c, 2.0, with_alpha(Color32::WHITE, alpha));
        }
        FestivalKind::Valentines => {
            draw_heart(painter, c, r * 1.1, col);
        }
        FestivalKind::Songkran => {
            let top = Pos2::new(c.x, c.y - r);
            let left = Pos2::new(c.x - r * 0.65, c.y + r * 0.2);
            let right = Pos2::new(c.x + r * 0.65, c.y + r * 0.2);
            painter.add(egui::Shape::convex_polygon(vec![top, right, left], col, Stroke::NONE));
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.25), r * 0.64, col);
        }
        FestivalKind::Halloween => {
            painter.circle_filled(c, r * 0.85, col);
            painter.circle_filled(c + Vec2::new(r * 0.35, -r * 0.15), r * 0.72, with_alpha(Color32::from_rgb(15, 23, 42), alpha));
        }
    }
}

fn paint_fireworks_and_confetti(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    let palette = [
        Color32::from_rgb(250, 204, 21), // Gold
        Color32::from_rgb(56, 189, 248), // Cyan
        Color32::from_rgb(244, 63, 94),  // Rose
        Color32::from_rgb(168, 85, 247), // Violet
        Color32::from_rgb(52, 211, 153), // Emerald
        Color32::from_rgb(251, 146, 60), // Amber
    ];

    // 7 staggered firework bursts across the upper sky
    for b in 0..7u32 {
        let cycle = 2.6 + hash01(b * 31 + 3) * 1.4;
        let phase = (t + hash01(b * 17 + 9) * cycle) % cycle;
        let burst_id = ((t + hash01(b * 17 + 9) * cycle) / cycle).floor() as u32;
        let seed = b * 997 + burst_id * 131;

        let cx = screen.left() + screen.width() * (0.12 + hash01(seed + 1) * 0.76);
        let cy = screen.top() + screen.height() * (0.14 + hash01(seed + 2) * 0.36);
        let col = palette[(seed as usize) % palette.len()];

        let launch_dur = 0.55;
        if phase < launch_dur {
            let p = phase / launch_dur;
            let start_y = screen.bottom();
            let cur_y = start_y + (cy - start_y) * (1.0 - (1.0 - p) * (1.0 - p));
            painter.line_segment(
                [Pos2::new(cx, cur_y + 18.0), Pos2::new(cx, cur_y)],
                Stroke::new(2.0_f32, with_alpha(col, 0.75 * alpha)),
            );
            painter.circle_filled(Pos2::new(cx, cur_y), 2.5, with_alpha(Color32::WHITE, alpha));
        } else {
            let bt = phase - launch_dur;
            let life = (1.0 - bt / (cycle - launch_dur)).clamp(0.0, 1.0);
            if life <= 0.02 {
                continue;
            }
            let max_r = 58.0 + hash01(seed + 5) * 52.0;
            let rays = 18u32;
            for r_i in 0..rays {
                let ang = (r_i as f32 / rays as f32) * std::f32::consts::TAU + hash01(seed + r_i * 7) * 0.16;
                let spd = 0.75 + hash01(seed + r_i * 13) * 0.35;
                let dist = max_r * spd * (1.0 - (-3.2 * bt).exp());
                let prev_dist = max_r * spd * (1.0 - (-3.2 * (bt - 0.10).max(0.0)).exp());
                let grav = 28.0 * bt * bt;
                let prev_grav = 28.0 * (bt - 0.10).max(0.0).powi(2);
                let p_now = Pos2::new(cx + ang.cos() * dist, cy + ang.sin() * dist + grav);
                let p_prev = Pos2::new(cx + ang.cos() * prev_dist, cy + ang.sin() * prev_dist + prev_grav);
                let spark_col = if r_i % 3 == 0 { Color32::from_rgb(254, 249, 195) } else { col };
                painter.line_segment(
                    [p_prev, p_now],
                    Stroke::new(2.0 * life + 0.5, with_alpha(spark_col, life * alpha)),
                );
                painter.circle_filled(p_now, 2.2 * life, with_alpha(Color32::WHITE, life * 0.9 * alpha));
            }
        }
    }

    // 48 fluttering confetti ribbons
    for i in 0..48u32 {
        let x0 = screen.left() + hash01(i * 41 + 11) * screen.width();
        let speed = 55.0 + hash01(i * 53 + 7) * 75.0;
        let y_off = hash01(i * 29 + 5) * screen.height();
        let y = screen.top() + ((y_off + t * speed) % (screen.height() + 40.0)) - 20.0;
        let sway = (t * (2.0 + hash01(i * 19) * 2.5) + i as f32).sin() * 22.0;
        let x = x0 + sway;
        let spin = t * (3.5 + hash01(i * 23) * 4.0) + i as f32;
        let w = 6.5 * spin.cos().abs().max(0.25);
        let h = 3.2;
        let col = palette[(i as usize) % palette.len()];
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(x, y), Vec2::new(w, h)),
            1.0,
            with_alpha(col, 0.85 * alpha),
        );
    }
}

fn paint_lanterns(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32, red_theme: bool) {
    // 22 warm glowing lanterns drifting upward
    for i in 0..22u32 {
        let x0 = screen.left() + (0.04 + hash01(i * 37 + 3) * 0.92) * screen.width();
        let speed = 28.0 + hash01(i * 43 + 7) * 34.0;
        let y_start = hash01(i * 19 + 11) * (screen.height() + 80.0);
        let y = screen.bottom() + 40.0 - ((y_start + t * speed) % (screen.height() + 90.0));
        let sway = (t * 1.1 + i as f32 * 1.7).sin() * 18.0;
        let c = Pos2::new(x0 + sway, y);
        let scale = 0.72 + hash01(i * 61 + 5) * 0.55;
        let w = 18.0 * scale;
        let h = 24.0 * scale;

        let flicker = 0.85 + 0.15 * (t * 6.0 + i as f32 * 2.3).sin();
        let glow_col = if red_theme {
            Color32::from_rgb(248, 113, 113)
        } else {
            Color32::from_rgb(251, 191, 36)
        };
        let body_col = if red_theme {
            Color32::from_rgb(220, 38, 38)
        } else {
            Color32::from_rgb(245, 158, 11)
        };

        // Soft outer lantern halo
        painter.circle_filled(c, h * 0.85, with_alpha(glow_col, 0.14 * flicker * alpha));
        let body = Rect::from_center_size(c, Vec2::new(w, h));
        painter.rect_filled(body, 6.0 * scale, with_alpha(body_col, 0.88 * alpha));
        painter.circle_filled(
            Pos2::new(c.x, c.y + h * 0.15),
            w * 0.28,
            with_alpha(Color32::from_rgb(254, 243, 199), 0.9 * flicker * alpha),
        );
        // Gold top/bottom caps + tassel for Lunar New Year
        let gold = with_alpha(Color32::from_rgb(250, 204, 21), 0.9 * alpha);
        painter.line_segment(
            [Pos2::new(c.x - w * 0.35, body.min.y), Pos2::new(c.x + w * 0.35, body.min.y)],
            Stroke::new(2.0_f32, gold),
        );
        if red_theme {
            painter.line_segment(
                [Pos2::new(c.x, body.max.y), Pos2::new(c.x, body.max.y + 7.0 * scale)],
                Stroke::new(1.6_f32, gold),
            );
        }
    }

    // Floating gold sparkles
    for i in 0..30u32 {
        let x = screen.left() + hash01(i * 71 + 13) * screen.width();
        let y = screen.bottom() - ((hash01(i * 83 + 2) * screen.height() + t * 42.0) % screen.height());
        let tw = (t * 4.5 + i as f32).sin().abs();
        painter.circle_filled(
            Pos2::new(x, y),
            1.6 + tw * 1.4,
            with_alpha(Color32::from_rgb(254, 240, 138), tw * 0.85 * alpha),
        );
    }
}

fn paint_snowflakes(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    for i in 0..56u32 {
        let x0 = screen.left() + hash01(i * 47 + 5) * screen.width();
        let speed = 34.0 + hash01(i * 29 + 13) * 46.0;
        let y_off = hash01(i * 61 + 3) * screen.height();
        let y = screen.top() + ((y_off + t * speed) % (screen.height() + 30.0)) - 15.0;
        let sway = (t * (0.9 + hash01(i * 17) * 1.1) + i as f32).sin() * 26.0;
        let c = Pos2::new(x0 + sway, y);
        let r = 3.2 + hash01(i * 31 + 9) * 5.0;
        let rot = t * 0.6 + i as f32;
        let col = with_alpha(Color32::from_rgb(186, 230, 253), 0.85 * alpha);
        if r > 5.0 {
            for arm in 0..6 {
                let ang = rot + (arm as f32) * std::f32::consts::FRAC_PI_3;
                let tip = c + Vec2::angled(ang) * r;
                painter.line_segment([c, tip], Stroke::new(1.2_f32, col));
            }
            painter.circle_filled(c, 1.4, with_alpha(Color32::WHITE, 0.9 * alpha));
        } else {
            painter.circle_filled(c, r * 0.5, with_alpha(Color32::from_rgb(224, 242, 254), 0.8 * alpha));
        }
    }
}

fn draw_heart(painter: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    let left_lobe = Pos2::new(c.x - r * 0.38, c.y - r * 0.22);
    let right_lobe = Pos2::new(c.x + r * 0.38, c.y - r * 0.22);
    painter.circle_filled(left_lobe, r * 0.44, col);
    painter.circle_filled(right_lobe, r * 0.44, col);
    let tri = vec![
        Pos2::new(c.x - r * 0.78, c.y - r * 0.05),
        Pos2::new(c.x + r * 0.78, c.y - r * 0.05),
        Pos2::new(c.x, c.y + r * 0.82),
    ];
    painter.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
}

fn paint_hearts(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    let colors = [
        Color32::from_rgb(244, 63, 94),
        Color32::from_rgb(251, 113, 133),
        Color32::from_rgb(236, 72, 153),
        Color32::from_rgb(253, 164, 175),
    ];
    for i in 0..34u32 {
        let x0 = screen.left() + hash01(i * 53 + 7) * screen.width();
        let speed = 32.0 + hash01(i * 37 + 11) * 42.0;
        let y_off = hash01(i * 23 + 3) * (screen.height() + 40.0);
        let y = screen.bottom() + 20.0 - ((y_off + t * speed) % (screen.height() + 60.0));
        let sway = (t * 1.6 + i as f32).sin() * 20.0;
        let r = 5.5 + hash01(i * 41 + 5) * 6.5;
        let col = with_alpha(colors[(i as usize) % colors.len()], 0.82 * alpha);
        draw_heart(painter, Pos2::new(x0 + sway, y), r, col);
    }
}

fn paint_songkran(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    // Sparkling water droplets & jasmine blossoms
    for i in 0..44u32 {
        let x0 = screen.left() + hash01(i * 43 + 9) * screen.width();
        let speed = 62.0 + hash01(i * 29 + 5) * 78.0;
        let y_off = hash01(i * 67 + 1) * screen.height();
        let y = screen.top() + ((y_off + t * speed) % (screen.height() + 40.0)) - 20.0;
        let sway = (t * 1.8 + i as f32).sin() * 14.0;
        let c = Pos2::new(x0 + sway, y);

        if i % 4 == 0 {
            // White jasmine blossom (5 petals + soft yellow center)
            let pr = 3.8 + hash01(i * 19) * 2.4;
            let rot = t * 1.2 + i as f32;
            let petal_col = with_alpha(Color32::from_rgb(248, 250, 252), 0.9 * alpha);
            for p in 0..5 {
                let ang = rot + (p as f32) * (std::f32::consts::TAU / 5.0);
                painter.circle_filled(c + Vec2::angled(ang) * (pr * 0.65), pr * 0.45, petal_col);
            }
            painter.circle_filled(c, pr * 0.3, with_alpha(Color32::from_rgb(250, 204, 21), 0.9 * alpha));
        } else {
            // Sparkling cyan/sky water droplet
            let r = 3.2 + hash01(i * 31 + 3) * 3.8;
            let col = with_alpha(
                if i % 2 == 0 {
                    Color32::from_rgb(56, 189, 248)
                } else {
                    Color32::from_rgb(14, 165, 233)
                },
                0.78 * alpha,
            );
            let top = Pos2::new(c.x, c.y - r * 1.3);
            let left = Pos2::new(c.x - r * 0.65, c.y + r * 0.15);
            let right = Pos2::new(c.x + r * 0.65, c.y + r * 0.15);
            painter.add(egui::Shape::convex_polygon(vec![top, right, left], col, Stroke::NONE));
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.2), r * 0.64, col);
            painter.circle_filled(
                Pos2::new(c.x - r * 0.2, c.y + r * 0.05),
                r * 0.18,
                with_alpha(Color32::WHITE, 0.85 * alpha),
            );
        }
    }
}

fn paint_halloween(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    // Glowing orange & violet embers
    for i in 0..32u32 {
        let x0 = screen.left() + hash01(i * 59 + 3) * screen.width();
        let speed = 30.0 + hash01(i * 31 + 7) * 40.0;
        let y_off = hash01(i * 19 + 11) * screen.height();
        let y = screen.bottom() - ((y_off + t * speed) % (screen.height() + 30.0));
        let sway = (t * 2.2 + i as f32).sin() * 18.0;
        let col = if i % 2 == 0 {
            Color32::from_rgb(249, 115, 22)
        } else {
            Color32::from_rgb(168, 85, 247)
        };
        painter.circle_filled(
            Pos2::new(x0 + sway, y),
            2.4 + hash01(i * 13) * 2.6,
            with_alpha(col, 0.82 * alpha),
        );
    }
    // 10 flapping bat silhouettes gliding across the top half
    for i in 0..10u32 {
        let speed = 68.0 + hash01(i * 41 + 5) * 55.0;
        let x = screen.left() - 40.0 + ((hash01(i * 23) * (screen.width() + 80.0) + t * speed) % (screen.width() + 90.0));
        let y = screen.top() + (0.10 + hash01(i * 37 + 9) * 0.42) * screen.height()
            + (t * 3.0 + i as f32).sin() * 12.0;
        let flap = (t * 11.0 + i as f32 * 2.0).sin() * 5.0;
        let s = 10.0 + hash01(i * 17) * 5.0;
        let c = Pos2::new(x, y);
        let col = with_alpha(Color32::from_rgb(30, 27, 75), 0.82 * alpha);
        let stroke = Stroke::new(2.4_f32, col);
        painter.line_segment([c, Pos2::new(c.x - s, c.y - flap)], stroke);
        painter.line_segment([c, Pos2::new(c.x + s, c.y - flap)], stroke);
        painter.circle_filled(c, 2.6, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn festival_date_detection_covers_major_holidays() {
        assert_eq!(detect_festival(2027, 1, 1), Some(FestivalKind::NewYear));
        assert_eq!(detect_festival(2026, 12, 31), Some(FestivalKind::NewYear));
        assert_eq!(detect_festival(2027, 2, 6), Some(FestivalKind::LunarNewYear));
        assert_eq!(detect_festival(2027, 2, 14), Some(FestivalKind::Valentines));
        assert_eq!(detect_festival(2027, 4, 13), Some(FestivalKind::Songkran));
        assert_eq!(detect_festival(2027, 10, 31), Some(FestivalKind::Halloween));
        assert_eq!(detect_festival(2027, 11, 13), Some(FestivalKind::LoyKrathong));
        assert_eq!(detect_festival(2027, 12, 25), Some(FestivalKind::Christmas));
        assert_eq!(detect_festival(2027, 6, 10), None);
    }
}
