use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2};

/// User's locally detected country/region (from browser timezone/locale — zero external calls).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionCode {
    Global,
    TH,
    JP,
    KR,
    VN,
    CN,
    TW,
    HK,
    SG,
    MY,
    ID,
    IN,
    US,
    CA,
    MX,
    BR,
    FR,
    DE,
    IE,
    GB,
    AU,
    ME, // Middle East / Islamic calendar sphere
}

impl RegionCode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::TH => "Thailand (TH)",
            Self::JP => "Japan (JP)",
            Self::KR => "South Korea (KR)",
            Self::VN => "Vietnam (VN)",
            Self::CN => "China (CN)",
            Self::TW => "Taiwan (TW)",
            Self::HK => "Hong Kong (HK)",
            Self::SG => "Singapore (SG)",
            Self::MY => "Malaysia (MY)",
            Self::ID => "Indonesia (ID)",
            Self::IN => "India (IN)",
            Self::US => "United States (US)",
            Self::CA => "Canada (CA)",
            Self::MX => "Mexico (MX)",
            Self::BR => "Brazil (BR)",
            Self::FR => "France (FR)",
            Self::DE => "Germany (DE)",
            Self::IE => "Ireland (IE)",
            Self::GB => "United Kingdom (GB)",
            Self::AU => "Australia (AU)",
            Self::ME => "Middle East",
        }
    }

    pub fn observes_lunar_new_year(self) -> bool {
        matches!(
            self,
            Self::CN | Self::TW | Self::HK | Self::SG | Self::MY | Self::VN | Self::KR | Self::TH | Self::ID
        )
    }

    pub fn observes_mid_autumn(self) -> bool {
        matches!(
            self,
            Self::CN | Self::TW | Self::HK | Self::SG | Self::MY | Self::VN | Self::KR
        )
    }

    pub fn observes_eid(self) -> bool {
        matches!(self, Self::ID | Self::MY | Self::ME)
    }
}

/// Famous global & country-specific local festivals with custom vector particle effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FestivalKind {
    // Global
    NewYear,
    Valentines,
    Halloween,
    Christmas,
    // Thailand
    Songkran,
    LoyKrathong,
    // East & Southeast Asia
    LunarNewYear,
    MidAutumn,
    // Japan
    SakuraHanami,
    Tanabata,
    // India
    Holi,
    Diwali,
    // Americas
    IndependenceDayUS,
    ThanksgivingUS,
    CanadaDay,
    DiaDeLosMuertos,
    BrazilCarnival,
    // Europe
    BastilleDay,
    Oktoberfest,
    StPatricksDay,
    // Oceania
    AustraliaDay,
    // Islamic / SE Asia / Middle East
    EidAlFitr,
}

impl FestivalKind {
    pub const GLOBAL: &'static [FestivalKind] = &[
        FestivalKind::NewYear,
        FestivalKind::Valentines,
        FestivalKind::Halloween,
        FestivalKind::Christmas,
    ];

    pub const LOCAL: &'static [FestivalKind] = &[
        FestivalKind::Songkran,
        FestivalKind::LoyKrathong,
        FestivalKind::LunarNewYear,
        FestivalKind::MidAutumn,
        FestivalKind::SakuraHanami,
        FestivalKind::Tanabata,
        FestivalKind::Holi,
        FestivalKind::Diwali,
        FestivalKind::EidAlFitr,
        FestivalKind::IndependenceDayUS,
        FestivalKind::ThanksgivingUS,
        FestivalKind::CanadaDay,
        FestivalKind::DiaDeLosMuertos,
        FestivalKind::BrazilCarnival,
        FestivalKind::BastilleDay,
        FestivalKind::Oktoberfest,
        FestivalKind::StPatricksDay,
        FestivalKind::AustraliaDay,
    ];

    pub fn storage_id(self) -> &'static str {
        match self {
            Self::NewYear => "new_year",
            Self::Valentines => "valentines",
            Self::Halloween => "halloween",
            Self::Christmas => "christmas",
            Self::Songkran => "songkran",
            Self::LoyKrathong => "loy_krathong",
            Self::LunarNewYear => "lunar_new_year",
            Self::MidAutumn => "mid_autumn",
            Self::SakuraHanami => "sakura_hanami",
            Self::Tanabata => "tanabata",
            Self::Holi => "holi",
            Self::Diwali => "diwali",
            Self::IndependenceDayUS => "july4_us",
            Self::ThanksgivingUS => "thanksgiving_us",
            Self::CanadaDay => "canada_day",
            Self::DiaDeLosMuertos => "dia_de_los_muertos",
            Self::BrazilCarnival => "brazil_carnival",
            Self::BastilleDay => "bastille_day",
            Self::Oktoberfest => "oktoberfest",
            Self::StPatricksDay => "st_patricks_day",
            Self::AustraliaDay => "australia_day",
            Self::EidAlFitr => "eid_al_fitr",
        }
    }

    pub fn menu_label(self) -> &'static str {
        match self {
            Self::NewYear => "New Year (Fireworks & Confetti)",
            Self::Valentines => "Valentine's Day (Floating Hearts)",
            Self::Halloween => "Halloween (Bats & Embers)",
            Self::Christmas => "Christmas (Snowflakes)",
            Self::Songkran => "Thailand: Songkran (Water & Jasmine)",
            Self::LoyKrathong => "Thailand: Loy Krathong (Sky Lanterns)",
            Self::LunarNewYear => "Asia: Lunar New Year / Tet / Seollal",
            Self::MidAutumn => "Asia: Mid-Autumn / Chuseok",
            Self::SakuraHanami => "Japan: Sakura / Hanami (Blossoms)",
            Self::Tanabata => "Japan: Tanabata (Star Festival)",
            Self::Holi => "India: Holi (Festival of Colors)",
            Self::Diwali => "India: Diwali (Festival of Lights)",
            Self::EidAlFitr => "Eid al-Fitr (Crescent & Lanterns)",
            Self::IndependenceDayUS => "USA: 4th of July (Fireworks)",
            Self::ThanksgivingUS => "USA: Thanksgiving (Autumn Leaves)",
            Self::CanadaDay => "Canada: Canada Day (Fireworks)",
            Self::DiaDeLosMuertos => "Mexico: Dia de los Muertos (Marigolds)",
            Self::BrazilCarnival => "Brazil: Carnival (Streamers)",
            Self::BastilleDay => "France: Bastille Day (Tricolor)",
            Self::Oktoberfest => "Germany: Oktoberfest (Bavarian)",
            Self::StPatricksDay => "Ireland: St. Patrick's Day (Shamrocks)",
            Self::AustraliaDay => "Australia: Australia Day (Southern Cross)",
        }
    }

    pub fn greeting(self, year: i32, region: RegionCode) -> String {
        match self {
            Self::NewYear => format!("Happy New Year {year}!"),
            Self::Valentines => "Happy Valentine's Day!".to_string(),
            Self::Halloween => "Happy Halloween!".to_string(),
            Self::Christmas => "Merry Christmas!".to_string(),
            Self::Songkran => "Sawasdee Pee Mai — Happy Songkran!".to_string(),
            Self::LoyKrathong => "Happy Loy Krathong!".to_string(),
            Self::LunarNewYear => match region {
                RegionCode::VN => "Chuc Mung Nam Moi — Happy Tet!".to_string(),
                RegionCode::KR => "Happy Seollal — Lunar New Year!".to_string(),
                _ => "Happy Lunar New Year!".to_string(),
            },
            Self::MidAutumn => match region {
                RegionCode::KR => "Happy Chuseok!".to_string(),
                _ => "Happy Mid-Autumn Festival!".to_string(),
            },
            Self::SakuraHanami => "Happy Sakura Season — Hanami!".to_string(),
            Self::Tanabata => "Happy Tanabata — Star Festival!".to_string(),
            Self::Holi => "Happy Holi — Festival of Colors!".to_string(),
            Self::Diwali => "Happy Diwali — Festival of Lights!".to_string(),
            Self::EidAlFitr => "Eid Mubarak!".to_string(),
            Self::IndependenceDayUS => "Happy 4th of July!".to_string(),
            Self::ThanksgivingUS => "Happy Thanksgiving!".to_string(),
            Self::CanadaDay => "Happy Canada Day!".to_string(),
            Self::DiaDeLosMuertos => "Feliz Dia de los Muertos!".to_string(),
            Self::BrazilCarnival => "Happy Carnival!".to_string(),
            Self::BastilleDay => "Joyeux 14 Juillet — Bastille Day!".to_string(),
            Self::Oktoberfest => "Prost! Happy Oktoberfest!".to_string(),
            Self::StPatricksDay => "Happy St. Patrick's Day!".to_string(),
            Self::AustraliaDay => "Happy Australia Day!".to_string(),
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::NewYear => "Wishing you crisp architectures & smooth flows all year",
            Self::Valentines => "Built with love in 100% Rust",
            Self::Halloween => "No spooky outages tonight",
            Self::Christmas => "Warm holiday wishes from Bohat Draw",
            Self::Songkran => "Refreshing new beginnings & cool systems",
            Self::LoyKrathong => "Floating wishes & glowing ideas",
            Self::LunarNewYear => "Prosperity, good fortune & bug-free deployments",
            Self::MidAutumn => "Bright harvest moon & harmonious teams",
            Self::SakuraHanami => "Spring blossoms & fresh designs in bloom",
            Self::Tanabata => "Starlit wishes across the Milky Way",
            Self::Holi => "Vibrant colors, joy & creative energy",
            Self::Diwali => "Warm lights, clarity & bright breakthroughs",
            Self::EidAlFitr => "Peace, joy & blessings to you and yours",
            Self::IndependenceDayUS => "Celebrating freedom & bold engineering",
            Self::ThanksgivingUS => "Grateful for great teams & reliable systems",
            Self::CanadaDay => "Celebrating creativity from coast to coast",
            Self::DiaDeLosMuertos => "Marigold petals & cherished memories",
            Self::BrazilCarnival => "Rhythm, color & unstoppable momentum",
            Self::BastilleDay => "Liberte, Egalite & clean architecture",
            Self::Oktoberfest => "Cheers to great craft & smooth releases",
            Self::StPatricksDay => "May luck & zero-downtime follow your deploys",
            Self::AustraliaDay => "Under the Southern Cross — g'day & happy building",
        }
    }

    pub fn accent(self) -> Color32 {
        match self {
            Self::NewYear => Color32::from_rgb(250, 204, 21),
            Self::Valentines => Color32::from_rgb(244, 63, 94),
            Self::Halloween => Color32::from_rgb(249, 115, 22),
            Self::Christmas => Color32::from_rgb(56, 189, 248),
            Self::Songkran => Color32::from_rgb(14, 165, 233),
            Self::LoyKrathong => Color32::from_rgb(245, 158, 11),
            Self::LunarNewYear => Color32::from_rgb(239, 68, 68),
            Self::MidAutumn => Color32::from_rgb(251, 191, 36),
            Self::SakuraHanami => Color32::from_rgb(244, 114, 182),
            Self::Tanabata => Color32::from_rgb(129, 140, 248),
            Self::Holi => Color32::from_rgb(236, 72, 153),
            Self::Diwali => Color32::from_rgb(245, 158, 11),
            Self::EidAlFitr => Color32::from_rgb(16, 185, 129),
            Self::IndependenceDayUS => Color32::from_rgb(59, 130, 246),
            Self::ThanksgivingUS => Color32::from_rgb(217, 119, 6),
            Self::CanadaDay => Color32::from_rgb(220, 38, 38),
            Self::DiaDeLosMuertos => Color32::from_rgb(249, 115, 22),
            Self::BrazilCarnival => Color32::from_rgb(16, 185, 129),
            Self::BastilleDay => Color32::from_rgb(59, 130, 246),
            Self::Oktoberfest => Color32::from_rgb(56, 189, 248),
            Self::StPatricksDay => Color32::from_rgb(34, 197, 94),
            Self::AustraliaDay => Color32::from_rgb(250, 204, 21),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FestivalEffectState {
    pub region: RegionCode,
    pub active: Option<FestivalKind>,
    pub year: i32,
    pub elapsed: f32,
    pub duration: f32,
    pub dismissed: bool,
    pub marked_seen: bool,
}

impl FestivalEffectState {
    pub fn new_for_today() -> Self {
        let region = detect_local_region();
        let (year, month, day) = current_local_ymd();
        let display_year = if month == 12 && day == 31 { year + 1 } else { year };
        let active = detect_festival_for_region(year, month, day, region)
            .filter(|&kind| !has_seen_festival(kind, display_year));
        Self {
            region,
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

/// Map an IANA timezone string or BCP-47 locale tag to a `RegionCode`.
pub fn region_from_tz_or_locale(tz: &str, locale: &str) -> RegionCode {
    let t = tz.trim();
    match t {
        "Asia/Bangkok" => return RegionCode::TH,
        "Asia/Tokyo" => return RegionCode::JP,
        "Asia/Seoul" => return RegionCode::KR,
        "Asia/Ho_Chi_Minh" | "Asia/Saigon" => return RegionCode::VN,
        "Asia/Shanghai" | "Asia/Chongqing" | "Asia/Harbin" | "Asia/Urumqi" => return RegionCode::CN,
        "Asia/Taipei" => return RegionCode::TW,
        "Asia/Hong_Kong" => return RegionCode::HK,
        "Asia/Singapore" => return RegionCode::SG,
        "Asia/Kuala_Lumpur" | "Asia/Kuching" => return RegionCode::MY,
        "Asia/Jakarta" | "Asia/Makassar" | "Asia/Jayapura" | "Asia/Pontianak" => return RegionCode::ID,
        "Asia/Kolkata" | "Asia/Calcutta" => return RegionCode::IN,
        "Europe/Paris" => return RegionCode::FR,
        "Europe/Berlin" | "Europe/Busingen" => return RegionCode::DE,
        "Europe/Dublin" => return RegionCode::IE,
        "Europe/London" => return RegionCode::GB,
        "Asia/Riyadh" | "Asia/Dubai" | "Asia/Qatar" | "Asia/Kuwait" | "Asia/Bahrain"
        | "Asia/Muscat" | "Asia/Amman" | "Africa/Cairo" | "Europe/Istanbul" | "Asia/Karachi"
        | "Asia/Dhaka" => return RegionCode::ME,
        _ => {}
    }
    if t.starts_with("Australia/") {
        return RegionCode::AU;
    }
    if t.starts_with("America/Mexico")
        || t == "America/Cancun"
        || t == "America/Monterrey"
        || t == "America/Tijuana"
        || t == "America/Merida"
    {
        return RegionCode::MX;
    }
    if t == "America/Sao_Paulo"
        || t == "America/Fortaleza"
        || t == "America/Recife"
        || t == "America/Bahia"
        || t == "America/Manaus"
        || t == "America/Belem"
    {
        return RegionCode::BR;
    }
    if t == "America/Toronto"
        || t == "America/Vancouver"
        || t == "America/Edmonton"
        || t == "America/Winnipeg"
        || t == "America/Halifax"
        || t == "America/St_Johns"
        || t == "America/Regina"
    {
        return RegionCode::CA;
    }
    if t == "America/New_York"
        || t == "America/Chicago"
        || t == "America/Denver"
        || t == "America/Los_Angeles"
        || t == "America/Phoenix"
        || t == "America/Anchorage"
        || t == "Pacific/Honolulu"
        || t.starts_with("US/")
    {
        return RegionCode::US;
    }

    // Fallback to locale region subtag (e.g. "th-TH", "ja_JP.UTF-8", "en-US")
    let clean_loc = locale.split('.').next().unwrap_or("");
    let normalized = clean_loc.replace('_', "-");
    let parts: Vec<&str> = normalized.split('-').collect();
    if let Some(&reg) = parts.get(1) {
        match reg.to_ascii_uppercase().as_str() {
            "TH" => return RegionCode::TH,
            "JP" => return RegionCode::JP,
            "KR" => return RegionCode::KR,
            "VN" => return RegionCode::VN,
            "CN" => return RegionCode::CN,
            "TW" => return RegionCode::TW,
            "HK" => return RegionCode::HK,
            "SG" => return RegionCode::SG,
            "MY" => return RegionCode::MY,
            "ID" => return RegionCode::ID,
            "IN" => return RegionCode::IN,
            "US" => return RegionCode::US,
            "CA" => return RegionCode::CA,
            "MX" => return RegionCode::MX,
            "BR" => return RegionCode::BR,
            "FR" => return RegionCode::FR,
            "DE" => return RegionCode::DE,
            "IE" => return RegionCode::IE,
            "GB" => return RegionCode::GB,
            "AU" => return RegionCode::AU,
            "SA" | "AE" | "QA" | "KW" | "EG" | "TR" | "PK" | "BD" => return RegionCode::ME,
            _ => {}
        }
    }
    if let Some(&lang) = parts.first() {
        match lang.to_ascii_lowercase().as_str() {
            "th" => return RegionCode::TH,
            "ja" => return RegionCode::JP,
            "ko" => return RegionCode::KR,
            "vi" => return RegionCode::VN,
            "hi" => return RegionCode::IN,
            "id" => return RegionCode::ID,
            "fr" => return RegionCode::FR,
            "de" => return RegionCode::DE,
            _ => {}
        }
    }
    RegionCode::Global
}

#[cfg(target_arch = "wasm32")]
fn detect_local_region() -> RegionCode {
    let tz = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new())
        .resolved_options();
    let tz_str = js_sys::Reflect::get(&tz, &wasm_bindgen::JsValue::from_str("timeZone"))
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    let locale = web_sys::window()
        .and_then(|w| w.navigator().language())
        .unwrap_or_default();
    region_from_tz_or_locale(&tz_str, &locale)
}

#[cfg(not(target_arch = "wasm32"))]
fn detect_local_region() -> RegionCode {
    let tz = std::env::var("TZ").unwrap_or_default();
    let locale = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    region_from_tz_or_locale(&tz, &locale)
}

/// Detect famous global + local country festivals for `(year, month, day, region)`.
pub fn detect_festival_for_region(
    year: i32,
    month: u32,
    day: u32,
    region: RegionCode,
) -> Option<FestivalKind> {
    // 1. Global holidays (apply everywhere)
    if (month == 12 && day == 31) || (month == 1 && day <= 3) {
        return Some(FestivalKind::NewYear);
    }
    if month == 2 && day == 14 {
        return Some(FestivalKind::Valentines);
    }
    if month == 10 && (30..=31).contains(&day) {
        return Some(FestivalKind::Halloween);
    }
    if month == 12 && (24..=26).contains(&day) {
        return Some(FestivalKind::Christmas);
    }

    // 2. Country / Region-specific local festivals
    match region {
        RegionCode::TH => {
            if month == 4 && (13..=15).contains(&day) {
                return Some(FestivalKind::Songkran);
            }
            if matches_table(year, month, day, LOY_KRATHONG, 0, 1) {
                return Some(FestivalKind::LoyKrathong);
            }
        }
        RegionCode::JP => {
            if (month == 3 && day >= 28) || (month == 4 && day <= 7) {
                return Some(FestivalKind::SakuraHanami);
            }
            if month == 7 && day == 7 {
                return Some(FestivalKind::Tanabata);
            }
        }
        RegionCode::IN => {
            if matches_table(year, month, day, HOLI_DATES, 0, 1) {
                return Some(FestivalKind::Holi);
            }
            if matches_table(year, month, day, DIWALI_DATES, 0, 2) {
                return Some(FestivalKind::Diwali);
            }
        }
        RegionCode::US => {
            if month == 7 && day == 4 {
                return Some(FestivalKind::IndependenceDayUS);
            }
            if month == 11 && day == us_thanksgiving_day(year) {
                return Some(FestivalKind::ThanksgivingUS);
            }
        }
        RegionCode::CA => {
            if month == 7 && day == 1 {
                return Some(FestivalKind::CanadaDay);
            }
        }
        RegionCode::MX => {
            if month == 11 && (1..=2).contains(&day) {
                return Some(FestivalKind::DiaDeLosMuertos);
            }
        }
        RegionCode::BR => {
            if matches_table(year, month, day, BRAZIL_CARNIVAL, 0, 2) {
                return Some(FestivalKind::BrazilCarnival);
            }
        }
        RegionCode::FR => {
            if month == 7 && day == 14 {
                return Some(FestivalKind::BastilleDay);
            }
        }
        RegionCode::DE => {
            if (month == 9 && day >= 20) || (month == 10 && day <= 3) {
                return Some(FestivalKind::Oktoberfest);
            }
        }
        RegionCode::IE | RegionCode::GB => {
            if month == 3 && day == 17 {
                return Some(FestivalKind::StPatricksDay);
            }
        }
        RegionCode::AU => {
            if month == 1 && day == 26 {
                return Some(FestivalKind::AustraliaDay);
            }
        }
        _ => {}
    }

    // 3. Cross-regional cultural calendars
    if region.observes_lunar_new_year() && matches_table(year, month, day, LUNAR_NEW_YEARS, 0, 2) {
        return Some(FestivalKind::LunarNewYear);
    }
    if region.observes_mid_autumn() && matches_table(year, month, day, MID_AUTUMN_DATES, 0, 1) {
        return Some(FestivalKind::MidAutumn);
    }
    if region.observes_eid() && matches_table(year, month, day, EID_AL_FITR_DATES, 0, 2) {
        return Some(FestivalKind::EidAlFitr);
    }

    None
}

// Accurate lunar/lunisolar/movable holiday tables (2025–2035)
const LUNAR_NEW_YEARS: &[(i32, u32, u32)] = &[
    (2025, 1, 29), (2026, 2, 17), (2027, 2, 6), (2028, 1, 26), (2029, 2, 13),
    (2030, 2, 3), (2031, 1, 23), (2032, 2, 11), (2033, 1, 31), (2034, 2, 19), (2035, 2, 8),
];

const MID_AUTUMN_DATES: &[(i32, u32, u32)] = &[
    (2025, 10, 6), (2026, 9, 25), (2027, 9, 15), (2028, 10, 3), (2029, 9, 22),
    (2030, 9, 12), (2031, 10, 1), (2032, 9, 19), (2033, 9, 8), (2034, 9, 27), (2035, 9, 16),
];

const LOY_KRATHONG: &[(i32, u32, u32)] = &[
    (2025, 11, 5), (2026, 11, 24), (2027, 11, 13), (2028, 11, 2), (2029, 11, 20),
    (2030, 11, 9), (2031, 11, 28), (2032, 11, 17), (2033, 11, 6), (2034, 11, 25), (2035, 11, 14),
];

const HOLI_DATES: &[(i32, u32, u32)] = &[
    (2025, 3, 14), (2026, 3, 4), (2027, 3, 22), (2028, 3, 11), (2029, 3, 1),
    (2030, 3, 20), (2031, 3, 9), (2032, 3, 27), (2033, 3, 16), (2034, 3, 5), (2035, 3, 24),
];

const DIWALI_DATES: &[(i32, u32, u32)] = &[
    (2025, 10, 20), (2026, 11, 8), (2027, 10, 29), (2028, 10, 17), (2029, 11, 5),
    (2030, 10, 26), (2031, 11, 14), (2032, 11, 2), (2033, 10, 22), (2034, 11, 10), (2035, 10, 30),
];

const BRAZIL_CARNIVAL: &[(i32, u32, u32)] = &[
    (2025, 3, 1), (2026, 2, 14), (2027, 2, 6), (2028, 2, 26), (2029, 2, 10),
    (2030, 3, 2), (2031, 2, 22), (2032, 2, 7), (2033, 2, 26), (2034, 2, 18), (2035, 2, 3),
];

const EID_AL_FITR_DATES: &[(i32, u32, u32)] = &[
    (2025, 3, 30), (2026, 3, 20), (2027, 3, 9), (2028, 2, 26), (2029, 2, 14),
    (2030, 2, 4), (2031, 1, 24), (2032, 1, 14), (2033, 1, 2), (2034, 12, 12), (2035, 12, 1),
];

fn matches_table(
    year: i32,
    month: u32,
    day: u32,
    table: &[(i32, u32, u32)],
    before: i32,
    after: i32,
) -> bool {
    for &(y, m, d) in table {
        if year == y && is_within_days(year, month, day, m, d, before, after) {
            return true;
        }
    }
    false
}

/// 4th Thursday of November (Sakamoto's weekday formula: 0=Sun..6=Sat).
fn us_thanksgiving_day(year: i32) -> u32 {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = year;
    let dow_nov1 = ((y + y / 4 - y / 100 + y / 400 + t[10] + 1) % 7) as u32;
    let first_thu = 1 + (4 + 7 - dow_nov1) % 7;
    first_thu + 21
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
        FestivalKind::NewYear => paint_fireworks_and_confetti(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(250, 204, 21),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(244, 63, 94),
                Color32::from_rgb(168, 85, 247),
                Color32::from_rgb(52, 211, 153),
                Color32::from_rgb(251, 146, 60),
            ],
        ),
        FestivalKind::IndependenceDayUS | FestivalKind::BastilleDay => paint_fireworks_and_confetti(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(239, 68, 68),
                Color32::from_rgb(248, 250, 252),
                Color32::from_rgb(59, 130, 246),
            ],
        ),
        FestivalKind::CanadaDay => paint_fireworks_and_confetti(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(220, 38, 38),
                Color32::from_rgb(248, 250, 252),
                Color32::from_rgb(248, 113, 113),
            ],
        ),
        FestivalKind::AustraliaDay => paint_fireworks_and_confetti(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(250, 204, 21),
                Color32::from_rgb(16, 185, 129),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(248, 250, 252),
            ],
        ),
        FestivalKind::BrazilCarnival => paint_fireworks_and_confetti(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(16, 185, 129),
                Color32::from_rgb(250, 204, 21),
                Color32::from_rgb(37, 99, 235),
                Color32::from_rgb(244, 63, 94),
            ],
        ),
        FestivalKind::Oktoberfest => paint_confetti_only(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(248, 250, 252),
                Color32::from_rgb(250, 204, 21),
            ],
        ),
        FestivalKind::LunarNewYear => paint_lanterns(&painter, screen, t, master_alpha, true),
        FestivalKind::LoyKrathong | FestivalKind::MidAutumn | FestivalKind::Diwali => {
            paint_lanterns(&painter, screen, t, master_alpha, false);
        }
        FestivalKind::EidAlFitr => paint_eid_stars_and_lanterns(&painter, screen, t, master_alpha),
        FestivalKind::Christmas => paint_snowflakes(&painter, screen, t, master_alpha),
        FestivalKind::Valentines => paint_hearts(&painter, screen, t, master_alpha),
        FestivalKind::Songkran => paint_songkran(&painter, screen, t, master_alpha),
        FestivalKind::Halloween => paint_halloween(&painter, screen, t, master_alpha),
        FestivalKind::SakuraHanami => paint_petals(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(251, 207, 232),
                Color32::from_rgb(244, 114, 182),
                Color32::from_rgb(253, 242, 248),
            ],
        ),
        FestivalKind::DiaDeLosMuertos => paint_petals(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(249, 115, 22),
                Color32::from_rgb(250, 204, 21),
                Color32::from_rgb(168, 85, 247),
            ],
        ),
        FestivalKind::ThanksgivingUS => paint_petals(
            &painter,
            screen,
            t,
            master_alpha,
            &[
                Color32::from_rgb(217, 119, 6),
                Color32::from_rgb(234, 88, 12),
                Color32::from_rgb(185, 28, 28),
                Color32::from_rgb(234, 179, 8),
            ],
        ),
        FestivalKind::Tanabata => paint_tanabata_stars(&painter, screen, t, master_alpha),
        FestivalKind::Holi => paint_holi_bursts(&painter, screen, t, master_alpha),
        FestivalKind::StPatricksDay => paint_shamrocks(&painter, screen, t, master_alpha),
    }

    // Floating top-center greeting pill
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
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                            paint_festival_badge_icon(ui.painter(), icon_rect, kind, accent, pill_alpha);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                                ui.label(
                                    RichText::new(kind.greeting(state.year, state.region))
                                        .size(13.5)
                                        .strong()
                                        .color(with_alpha(Color32::WHITE, pill_alpha)),
                                );
                                ui.label(
                                    RichText::new(kind.subtitle())
                                        .size(10.5)
                                        .color(with_alpha(
                                            Color32::from_rgb(203, 213, 225),
                                            pill_alpha,
                                        )),
                                );
                            });
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("x")
                                            .size(11.0)
                                            .strong()
                                            .color(with_alpha(
                                                Color32::from_rgb(148, 163, 184),
                                                pill_alpha,
                                            )),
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
        FestivalKind::NewYear
        | FestivalKind::IndependenceDayUS
        | FestivalKind::CanadaDay
        | FestivalKind::BastilleDay
        | FestivalKind::AustraliaDay
        | FestivalKind::BrazilCarnival
        | FestivalKind::Oktoberfest
        | FestivalKind::Tanabata => {
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let inner = c + Vec2::angled(ang) * (r * 0.3);
                let outer = c + Vec2::angled(ang) * r;
                painter.line_segment([inner, outer], Stroke::new(1.8_f32, col));
            }
            painter.circle_filled(c, r * 0.25, with_alpha(Color32::WHITE, alpha));
        }
        FestivalKind::LunarNewYear
        | FestivalKind::LoyKrathong
        | FestivalKind::MidAutumn
        | FestivalKind::Diwali => {
            let body = Rect::from_center_size(c, Vec2::new(r * 1.35, r * 1.65));
            painter.rect_filled(body, 5.0, col);
            painter.circle_filled(
                c + Vec2::new(0.0, r * 0.15),
                r * 0.32,
                with_alpha(Color32::from_rgb(254, 240, 138), alpha),
            );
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
        FestivalKind::Valentines => draw_heart(painter, c, r * 1.1, col),
        FestivalKind::Songkran => {
            let top = Pos2::new(c.x, c.y - r);
            let left = Pos2::new(c.x - r * 0.65, c.y + r * 0.2);
            let right = Pos2::new(c.x + r * 0.65, c.y + r * 0.2);
            painter.add(egui::Shape::convex_polygon(vec![top, right, left], col, Stroke::NONE));
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.25), r * 0.64, col);
        }
        FestivalKind::Halloween | FestivalKind::EidAlFitr => {
            painter.circle_filled(c, r * 0.85, col);
            painter.circle_filled(
                c + Vec2::new(r * 0.35, -r * 0.15),
                r * 0.72,
                with_alpha(Color32::from_rgb(15, 23, 42), alpha),
            );
        }
        FestivalKind::SakuraHanami
        | FestivalKind::DiaDeLosMuertos
        | FestivalKind::ThanksgivingUS
        | FestivalKind::Holi => {
            for p in 0..5 {
                let ang = (p as f32) * (std::f32::consts::TAU / 5.0);
                painter.circle_filled(c + Vec2::angled(ang) * (r * 0.55), r * 0.42, col);
            }
            painter.circle_filled(c, r * 0.28, with_alpha(Color32::from_rgb(254, 240, 138), alpha));
        }
        FestivalKind::StPatricksDay => {
            for p in 0..3 {
                let ang = -std::f32::consts::FRAC_PI_2 + (p as f32) * (std::f32::consts::TAU / 3.0);
                painter.circle_filled(c + Vec2::angled(ang) * (r * 0.45), r * 0.44, col);
            }
            painter.line_segment([c, Pos2::new(c.x, c.y + r)], Stroke::new(1.8_f32, col));
        }
    }
}

fn paint_fireworks_and_confetti(
    painter: &egui::Painter,
    screen: Rect,
    t: f32,
    alpha: f32,
    palette: &[Color32],
) {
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
                let ang = (r_i as f32 / rays as f32) * std::f32::consts::TAU
                    + hash01(seed + r_i * 7) * 0.16;
                let spd = 0.75 + hash01(seed + r_i * 13) * 0.35;
                let dist = max_r * spd * (1.0 - (-3.2 * bt).exp());
                let prev_dist = max_r * spd * (1.0 - (-3.2 * (bt - 0.10).max(0.0)).exp());
                let grav = 28.0 * bt * bt;
                let prev_grav = 28.0 * (bt - 0.10).max(0.0).powi(2);
                let p_now = Pos2::new(cx + ang.cos() * dist, cy + ang.sin() * dist + grav);
                let p_prev = Pos2::new(cx + ang.cos() * prev_dist, cy + ang.sin() * prev_dist + prev_grav);
                let spark_col = if r_i % 3 == 0 {
                    Color32::from_rgb(254, 249, 195)
                } else {
                    col
                };
                painter.line_segment(
                    [p_prev, p_now],
                    Stroke::new(2.0 * life + 0.5, with_alpha(spark_col, life * alpha)),
                );
                painter.circle_filled(p_now, 2.2 * life, with_alpha(Color32::WHITE, life * 0.9 * alpha));
            }
        }
    }
    paint_confetti_only(painter, screen, t, alpha, palette);
}

fn paint_confetti_only(
    painter: &egui::Painter,
    screen: Rect,
    t: f32,
    alpha: f32,
    palette: &[Color32],
) {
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

        painter.circle_filled(c, h * 0.85, with_alpha(glow_col, 0.14 * flicker * alpha));
        let body = Rect::from_center_size(c, Vec2::new(w, h));
        painter.rect_filled(body, 6.0 * scale, with_alpha(body_col, 0.88 * alpha));
        painter.circle_filled(
            Pos2::new(c.x, c.y + h * 0.15),
            w * 0.28,
            with_alpha(Color32::from_rgb(254, 243, 199), 0.9 * flicker * alpha),
        );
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

fn paint_eid_stars_and_lanterns(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    paint_lanterns(painter, screen, t, alpha * 0.85, false);
    // Emerald & gold twinkling stars across upper sky
    for i in 0..28u32 {
        let x = screen.left() + hash01(i * 53 + 7) * screen.width();
        let y = screen.top() + hash01(i * 37 + 11) * screen.height() * 0.55;
        let tw = 0.35 + 0.65 * (t * 3.8 + i as f32 * 1.3).sin().abs();
        let r = 3.5 + hash01(i * 19) * 3.5;
        let col = with_alpha(
            if i % 2 == 0 {
                Color32::from_rgb(16, 185, 129)
            } else {
                Color32::from_rgb(250, 204, 21)
            },
            tw * alpha,
        );
        painter.line_segment([Pos2::new(x - r, y), Pos2::new(x + r, y)], Stroke::new(1.4_f32, col));
        painter.line_segment([Pos2::new(x, y - r), Pos2::new(x, y + r)], Stroke::new(1.4_f32, col));
    }
}

fn paint_tanabata_stars(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    let colors = [
        Color32::from_rgb(129, 140, 248),
        Color32::from_rgb(56, 189, 248),
        Color32::from_rgb(244, 114, 182),
        Color32::from_rgb(250, 204, 21),
    ];
    for i in 0..42u32 {
        let x0 = screen.left() + hash01(i * 41 + 3) * screen.width();
        let y0 = screen.top() + hash01(i * 29 + 7) * screen.height() * 0.72;
        let tw = 0.3 + 0.7 * (t * (2.5 + hash01(i * 13) * 3.0) + i as f32).sin().abs();
        let r = 3.5 + hash01(i * 17) * 5.0;
        let col = with_alpha(colors[(i as usize) % colors.len()], tw * alpha);
        painter.line_segment([Pos2::new(x0 - r, y0), Pos2::new(x0 + r, y0)], Stroke::new(1.4_f32, col));
        painter.line_segment([Pos2::new(x0, y0 - r), Pos2::new(x0, y0 + r)], Stroke::new(1.4_f32, col));
        painter.circle_filled(Pos2::new(x0, y0), 1.5, with_alpha(Color32::WHITE, tw * alpha));
    }
}

fn paint_petals(
    painter: &egui::Painter,
    screen: Rect,
    t: f32,
    alpha: f32,
    palette: &[Color32],
) {
    for i in 0..50u32 {
        let x0 = screen.left() + hash01(i * 47 + 5) * screen.width();
        let speed = 38.0 + hash01(i * 31 + 9) * 52.0;
        let y_off = hash01(i * 61 + 3) * screen.height();
        let y = screen.top() + ((y_off + t * speed) % (screen.height() + 40.0)) - 20.0;
        let drift = t * (16.0 + hash01(i * 13) * 14.0) + (t * 1.6 + i as f32).sin() * 26.0;
        let x = screen.left() + ((x0 - screen.left() + drift) % (screen.width() + 40.0)) - 20.0;
        let spin = t * 2.8 + i as f32;
        let rx = 4.8 * spin.cos().abs().max(0.35);
        let ry = 3.0;
        let col = with_alpha(palette[(i as usize) % palette.len()], 0.88 * alpha);
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(x, y), Vec2::new(rx * 2.0, ry * 2.0)),
            ry,
            col,
        );
    }
}

fn paint_holi_bursts(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    let colors = [
        Color32::from_rgb(236, 72, 153), // Magenta
        Color32::from_rgb(250, 204, 21), // Yellow
        Color32::from_rgb(34, 197, 94),  // Green
        Color32::from_rgb(56, 189, 248), // Cyan
        Color32::from_rgb(249, 115, 22), // Orange
        Color32::from_rgb(168, 85, 247), // Purple
    ];
    for b in 0..8u32 {
        let cycle = 2.8 + hash01(b * 29 + 3) * 1.2;
        let phase = (t + hash01(b * 17 + 5) * cycle) % cycle;
        let burst_id = ((t + hash01(b * 17 + 5) * cycle) / cycle).floor() as u32;
        let seed = b * 733 + burst_id * 97;
        let cx = screen.left() + screen.width() * (0.10 + hash01(seed + 1) * 0.80);
        let cy = screen.top() + screen.height() * (0.15 + hash01(seed + 2) * 0.65);
        let life = (1.0 - phase / cycle).clamp(0.0, 1.0);
        let col = colors[(seed as usize) % colors.len()];
        // Soft expanding color powder cloud + droplets
        painter.circle_filled(
            Pos2::new(cx, cy),
            18.0 + phase * 38.0,
            with_alpha(col, 0.14 * life * alpha),
        );
        for p in 0..14u32 {
            let ang = (p as f32 / 14.0) * std::f32::consts::TAU + hash01(seed + p * 7) * 0.3;
            let dist = (12.0 + hash01(seed + p * 11) * 58.0) * (1.0 - (-2.5 * phase).exp());
            let pos = Pos2::new(cx + ang.cos() * dist, cy + ang.sin() * dist + 14.0 * phase * phase);
            painter.circle_filled(pos, (3.0 + hash01(seed + p * 5) * 4.0) * life, with_alpha(col, 0.85 * life * alpha));
        }
    }
}

fn paint_shamrocks(painter: &egui::Painter, screen: Rect, t: f32, alpha: f32) {
    for i in 0..34u32 {
        let x0 = screen.left() + hash01(i * 43 + 7) * screen.width();
        let speed = 36.0 + hash01(i * 29 + 3) * 44.0;
        let y_off = hash01(i * 53 + 11) * screen.height();
        let y = screen.top() + ((y_off + t * speed) % (screen.height() + 40.0)) - 20.0;
        let sway = (t * 1.5 + i as f32).sin() * 20.0;
        let c = Pos2::new(x0 + sway, y);
        let r = 4.2 + hash01(i * 19) * 3.5;
        let col = with_alpha(
            if i % 3 == 0 {
                Color32::from_rgb(16, 185, 129)
            } else {
                Color32::from_rgb(34, 197, 94)
            },
            0.85 * alpha,
        );
        for leaf in 0..3 {
            let ang = -std::f32::consts::FRAC_PI_2 + (leaf as f32) * (std::f32::consts::TAU / 3.0);
            painter.circle_filled(c + Vec2::angled(ang) * (r * 0.45), r * 0.46, col);
        }
        painter.line_segment([c, Pos2::new(c.x, c.y + r * 1.05)], Stroke::new(1.5_f32, col));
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
            painter.circle_filled(
                c,
                r * 0.5,
                with_alpha(Color32::from_rgb(224, 242, 254), 0.8 * alpha),
            );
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
    for i in 0..44u32 {
        let x0 = screen.left() + hash01(i * 43 + 9) * screen.width();
        let speed = 62.0 + hash01(i * 29 + 5) * 78.0;
        let y_off = hash01(i * 67 + 1) * screen.height();
        let y = screen.top() + ((y_off + t * speed) % (screen.height() + 40.0)) - 20.0;
        let sway = (t * 1.8 + i as f32).sin() * 14.0;
        let c = Pos2::new(x0 + sway, y);

        if i % 4 == 0 {
            let pr = 3.8 + hash01(i * 19) * 2.4;
            let rot = t * 1.2 + i as f32;
            let petal_col = with_alpha(Color32::from_rgb(248, 250, 252), 0.9 * alpha);
            for p in 0..5 {
                let ang = rot + (p as f32) * (std::f32::consts::TAU / 5.0);
                painter.circle_filled(c + Vec2::angled(ang) * (pr * 0.65), pr * 0.45, petal_col);
            }
            painter.circle_filled(
                c,
                pr * 0.3,
                with_alpha(Color32::from_rgb(250, 204, 21), 0.9 * alpha),
            );
        } else {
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
    for i in 0..10u32 {
        let speed = 68.0 + hash01(i * 41 + 5) * 55.0;
        let x = screen.left() - 40.0
            + ((hash01(i * 23) * (screen.width() + 80.0) + t * speed) % (screen.width() + 90.0));
        let y = screen.top()
            + (0.10 + hash01(i * 37 + 9) * 0.42) * screen.height()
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
    fn country_and_local_festival_detection() {
        // Region mapping from timezone & locale
        assert_eq!(region_from_tz_or_locale("Asia/Bangkok", "en-US"), RegionCode::TH);
        assert_eq!(region_from_tz_or_locale("Asia/Tokyo", ""), RegionCode::JP);
        assert_eq!(region_from_tz_or_locale("Asia/Kolkata", ""), RegionCode::IN);
        assert_eq!(region_from_tz_or_locale("America/New_York", ""), RegionCode::US);
        assert_eq!(region_from_tz_or_locale("Europe/Paris", ""), RegionCode::FR);
        assert_eq!(region_from_tz_or_locale("", "pt-BR"), RegionCode::BR);

        // Local festivals trigger ONLY for their respective regions
        assert_eq!(
            detect_festival_for_region(2027, 4, 13, RegionCode::TH),
            Some(FestivalKind::Songkran)
        );
        assert_eq!(detect_festival_for_region(2027, 4, 13, RegionCode::US), None);

        assert_eq!(
            detect_festival_for_region(2027, 4, 2, RegionCode::JP),
            Some(FestivalKind::SakuraHanami)
        );
        assert_eq!(
            detect_festival_for_region(2027, 10, 29, RegionCode::IN),
            Some(FestivalKind::Diwali)
        );
        assert_eq!(
            detect_festival_for_region(2027, 7, 4, RegionCode::US),
            Some(FestivalKind::IndependenceDayUS)
        );
        assert_eq!(
            detect_festival_for_region(2027, 11, 25, RegionCode::US),
            Some(FestivalKind::ThanksgivingUS)
        );
        assert_eq!(
            detect_festival_for_region(2027, 7, 14, RegionCode::FR),
            Some(FestivalKind::BastilleDay)
        );
        assert_eq!(
            detect_festival_for_region(2027, 11, 2, RegionCode::MX),
            Some(FestivalKind::DiaDeLosMuertos)
        );
        assert_eq!(
            detect_festival_for_region(2027, 3, 9, RegionCode::ID),
            Some(FestivalKind::EidAlFitr)
        );
        assert_eq!(
            detect_festival_for_region(2027, 2, 6, RegionCode::VN),
            Some(FestivalKind::LunarNewYear)
        );
        // Global holiday applies everywhere
        assert_eq!(
            detect_festival_for_region(2027, 1, 1, RegionCode::Global),
            Some(FestivalKind::NewYear)
        );
    }
}
